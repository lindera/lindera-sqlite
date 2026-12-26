//! Measures the ways to rank with the dependency pairs of the example `dependency_pairs` in
//! `examples/rust` on JQaRA (<https://huggingface.co/datasets/hotchpotch/JQaRA>), with FTS5, to
//! choose their weights. It measures as the program in `eval/` of lindera-tantivy does, with the
//! index of FTS5 in place of the one of Tantivy.
//!
//! JQaRA has, for each question, a list of candidate passages from Wikipedia, each judged
//! relevant (it has the answer) or not: 1,667 questions with 100 candidates in its split test,
//! and 1,737 with 50 in its split dev. As its own evaluator does, this program ranks the
//! candidates of each question among themselves, each as its title and its text joined by a
//! space, in tables of their own, and measures nDCG@10 and MRR@10.
//!
//! The words and the pairs are those of the example, with IPADIC:
//!
//! - The words: the table `docs`, in FTS5 with `lindera_tokenizer` and the configuration of the
//!   examples, `examples/ipadic.yml`. The query is an OR of the bunsetsu of
//!   the question, each in double quotes, as the way OR of the example, and the score of the
//!   words of a candidate is its `-bm25(docs)`.
//! - The pairs A and B of each text, which `lindera_sqlite_examples::pairs` makes as the example
//!   does. A candidate has the numbers of the pairs A and B of its question that it has, each
//!   pair once, as the table `doc_pairs` of the example counts them, and the BM25 of these pairs
//!   in `pairs_a` and `pairs_b`, FTS5 tables of the pairs, each pair as one token: its FNV-1a
//!   hash in hexadecimal, which `unicode61` keeps whole, where it would split a pair at `・`.
//!
//! Each way to rank is computed from these values:
//!
//! - the words alone;
//! - the words, plus a constant for each pair (the example);
//! - the words, plus the BM25 of the pairs times a weight;
//! - the words, times 1 plus a weight for each pair.
//!
//! It also measures the statement of the section "Index the pairs" of the page of the
//! documentation `docs/src/guide/dependency_pairs.md`, with its three tables of the extension,
//! each with `query any` and its configuration in `resources/`:
//! `words_any`, `pairs_any` and `particles_any`, queried with the question whole, in double
//! quotes. Two more ways come from their `-bm25()`:
//!
//! - the words of the section alone;
//! - the words of the section, plus the pairs and the pairs with a particle, each times a weight
//!   (the section).
//!
//! As in the example, a candidate that the query of the words does not find ranks after those it
//! finds, in every way: the words of the example for the ways of the example, and those of the
//! section for the ways of the section, as its statement keeps the documents of its table of the
//! words alone. Candidates of the same score are ordered by a hash of their `passage_row_id`:
//! JQaRA lists the relevant candidates of a question near the top, so the order of the list would
//! favor them.
//!
//! The weights of each way are those with the best nDCG@10 on dev. The program reports them on
//! test, with the p-value of a paired randomization test of the nDCG@10 of each question against
//! the words alone, of the example or of the section.
//!
//! Run it from the root of the repository, with the extension built with IPADIC and its model of
//! dependencies, and the two Parquet files of JQaRA:
//!
//! ```shell
//! make build FEATURES=embed-ipadic,embed-dependency-ipadic
//! LINDERA_SQLITE_LIB_DIR=$PWD/target/release cargo run --release --manifest-path eval/Cargo.toml -- \
//!     dev-00000-of-00001.parquet test-00000-of-00001.parquet
//! ```

use std::collections::{BTreeSet, HashMap};
use std::error::Error;
use std::fs::File;
use std::path::Path;
use std::time::Instant;

use lindera_sqlite_examples::pairs::{Pairs, Tokenizer, analyzer, pairs};
use lindera_sqlite_examples::{extension_path, join, open_with_extension, quoted};
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::record::Field as ParquetField;
use rusqlite::{Connection, params};

/// The number of rounds of the randomization test.
const ROUNDS: usize = 10_000;

/// The weights that each way tries, for the pairs A and for the pairs B. FTS5 scores the words
/// lower than Tantivy does, so the constants go lower than those of lindera-tantivy.
const CONSTANTS: [f64; 8] = [0.0, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 4.0];
const BM25_WEIGHTS: [f64; 6] = [0.0, 0.1, 0.25, 0.5, 1.0, 2.0];
const RELATIVE_WEIGHTS: [f64; 6] = [0.0, 0.05, 0.1, 0.25, 0.5, 1.0];

/// The weights of the example before this measurement: 1.0 for a pair A and 2.0 for a pair B.
const FORMER: Way = Way::Constant(1.0, 2.0);

/// The weights of the section "Index the pairs" before this measurement: the pairs once,
/// and the pairs with a particle twice.
const SECTION_FORMER: Way = Way::Section(1.0, 2.0);

/// The configuration of `lindera_tokenizer` for the table of the text: that of the examples.
const CONFIG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/ipadic.yml");

/// The tables of the section "Index the pairs", each with its configuration in
/// `resources/`: the words, the pairs, and the pairs with a particle.
const SECTION_TABLES: [(&str, &str); 3] = [
    (
        "words_any",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../resources/lindera.yml"),
    ),
    (
        "pairs_any",
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../resources/lindera-dependency-pairs.yml"
        ),
    ),
    (
        "particles_any",
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../resources/lindera-dependency-pairs-particle.yml"
        ),
    ),
];

/// The score of the words below which a found candidate counts as scored near 0: FTS5 floors at
/// 1e-6 the IDF of a word that half of the candidates or more have.
const NEAR_ZERO: f64 = 0.001;

/// A candidate passage of a question.
struct Candidate {
    /// Its `passage_row_id`.
    row_id: String,
    /// Its title and its text, joined by a space.
    text: String,
    /// Whether it is judged relevant.
    relevant: bool,
}

/// A question of JQaRA with its candidates.
struct Question {
    /// Its text.
    text: String,
    /// Its candidates, in the order of the dataset.
    candidates: Vec<Candidate>,
}

/// Reads the questions of a Parquet file of JQaRA, in the order of their first rows.
fn read_questions(path: &Path) -> Result<Vec<Question>, Box<dyn Error>> {
    let reader = SerializedFileReader::new(File::open(path)?)?;
    let mut questions: Vec<Question> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for row in reader.get_row_iter(None)? {
        let row = row?;
        let mut values: HashMap<&str, &ParquetField> = HashMap::new();
        for (name, field) in row.get_column_iter() {
            values.insert(name.as_str(), field);
        }
        let string = |name: &str| -> Result<String, Box<dyn Error>> {
            match values.get(name) {
                Some(ParquetField::Str(value)) => Ok(value.clone()),
                other => Err(format!("column {name}: {other:?}").into()),
            }
        };
        let relevant = match values.get("label") {
            Some(ParquetField::Long(label)) => *label == 1,
            other => return Err(format!("column label: {other:?}").into()),
        };
        let candidate = Candidate {
            row_id: string("passage_row_id")?,
            text: format!("{} {}", string("title")?, string("text")?),
            relevant,
        };
        let id = string("q_id")?;
        let position = *index.entry(id).or_insert_with(|| {
            questions.push(Question {
                text: String::new(),
                candidates: Vec::new(),
            });
            questions.len() - 1
        });
        if questions[position].candidates.is_empty() {
            questions[position].text = string("question")?;
        }
        questions[position].candidates.push(candidate);
    }
    Ok(questions)
}

/// The tables of a connection: the text, the pairs A and B, each pair as one token, and the
/// tables of the section "Index the pairs" ([`SECTION_TABLES`]). They are contentless, so
/// that `'delete-all'` empties them for each question, without creating them, and reading the
/// configurations of the tokenizer, again.
fn schema() -> String {
    let mut schema = format!(
        "CREATE VIRTUAL TABLE docs USING fts5(text, content = '',
             tokenize = \"lindera_tokenizer config '{CONFIG}'\");
         CREATE VIRTUAL TABLE pairs_a USING fts5(pairs, content = '', tokenize = 'unicode61');
         CREATE VIRTUAL TABLE pairs_b USING fts5(pairs, content = '', tokenize = 'unicode61');"
    );
    for (table, config) in SECTION_TABLES {
        schema.push_str(&format!(
            "
         CREATE VIRTUAL TABLE {table} USING fts5(text, content = '',
             tokenize = \"lindera_tokenizer config '{config}' query any\");"
        ));
    }
    schema
}

/// A connection to SQLite with the extension and the tables of [`schema`].
fn connect() -> Result<Connection, Box<dyn Error>> {
    let connection = open_with_extension();
    connection.execute_batch(&schema()).map_err(|error| {
        format!(
            "{error}: the extension could not load the configurations of the tables \
             (build it with the features embed-ipadic and embed-dependency-ipadic)"
        )
    })?;
    Ok(connection)
}

/// FNV-1a, a hash that does not change from run to run, for the tokens of the pairs and the
/// order of the ties.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

/// The token of `pair` in the tables of the pairs: its hash, in 16 hexadecimal digits.
fn token(pair: &str) -> String {
    format!("{:016x}", fnv1a(pair))
}

/// The text of a row of a table of the pairs: the tokens of `pairs`, joined by spaces.
fn tokens(pairs: &BTreeSet<String>) -> String {
    pairs
        .iter()
        .map(|pair| token(pair))
        .collect::<Vec<_>>()
        .join(" ")
}

/// An FTS5 query of the documents with any of `pairs`.
fn any_of(pairs: &BTreeSet<String>) -> String {
    pairs
        .iter()
        .map(|pair| quoted(&token(pair)))
        .collect::<Vec<_>>()
        .join(" OR ")
}

/// The score of each of the `n` rows of `table` that `query` finds, `-bm25()`, and `None` for
/// those it does not find. An empty query finds none.
fn matches(
    connection: &Connection,
    table: &str,
    query: &str,
    n: usize,
) -> rusqlite::Result<Vec<Option<f64>>> {
    let mut scores = vec![None; n];
    if query.is_empty() {
        return Ok(scores);
    }
    let mut statement = connection.prepare_cached(&format!(
        "SELECT rowid, -bm25({table}) FROM {table} WHERE {table} MATCH ?1"
    ))?;
    let rows = statement.query_map([query], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, f64>(1)?))
    })?;
    for row in rows {
        let (rowid, score) = row?;
        scores[(rowid - 1) as usize] = Some(score);
    }
    Ok(scores)
}

/// What the ways to rank need of a candidate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Features {
    /// Whether the query of the words finds it.
    found: bool,
    /// `-bm25(docs)` of the words of the question; 0 when it is not found.
    words: f64,
    /// The number of the pairs A of the question that it has.
    count_a: f64,
    /// The number of the pairs B of the question that it has.
    count_b: f64,
    /// `-bm25(pairs_a)` of the pairs A of the question.
    bm25_a: f64,
    /// `-bm25(pairs_b)` of the pairs B of the question.
    bm25_b: f64,
    /// Whether the words of the section "Index the pairs" find it.
    section_found: bool,
    /// `-bm25(words_any)` of the question; 0 when the words of the section do not find it.
    section_words: f64,
    /// `-bm25(pairs_any)` of the question.
    section_pairs: f64,
    /// `-bm25(particles_any)` of the question.
    section_particles: f64,
}

/// A question, analyzed and scored.
struct Scored {
    /// The features of its candidates.
    features: Vec<Features>,
    /// Whether each candidate is relevant.
    relevant: Vec<bool>,
    /// The key that orders the candidates of the same score.
    ties: Vec<u64>,
    /// Whether the question has a pair A and a pair B.
    has_pairs: (bool, bool),
}

/// Indexes the candidates of `question` in the tables of `connection`, and computes their
/// features.
fn score_question(
    analyzer: &Tokenizer,
    connection: &Connection,
    question: &Question,
) -> Result<Scored, Box<dyn Error>> {
    let n = question.candidates.len();
    let transaction = connection.unchecked_transaction()?;
    let section = SECTION_TABLES.map(|(table, _)| table);
    for table in ["docs", "pairs_a", "pairs_b"].iter().chain(&section) {
        connection.execute(
            &format!("INSERT INTO {table} ({table}) VALUES ('delete-all')"),
            [],
        )?;
    }
    let mut candidate_pairs: Vec<Pairs> = Vec::with_capacity(n);
    {
        let mut docs =
            connection.prepare_cached("INSERT INTO docs (rowid, text) VALUES (?1, ?2)")?;
        let mut pairs_a =
            connection.prepare_cached("INSERT INTO pairs_a (rowid, pairs) VALUES (?1, ?2)")?;
        let mut pairs_b =
            connection.prepare_cached("INSERT INTO pairs_b (rowid, pairs) VALUES (?1, ?2)")?;
        for (rowid, candidate) in (1_i64..).zip(&question.candidates) {
            let of_candidate = pairs(analyzer, &candidate.text)?;
            docs.execute(params![rowid, candidate.text])?;
            pairs_a.execute(params![rowid, tokens(&of_candidate.a)])?;
            pairs_b.execute(params![rowid, tokens(&of_candidate.b)])?;
            candidate_pairs.push(of_candidate);
            for table in section {
                connection
                    .prepare_cached(&format!(
                        "INSERT INTO {table} (rowid, text) VALUES (?1, ?2)"
                    ))?
                    .execute(params![rowid, candidate.text])?;
            }
        }
    }
    transaction.commit()?;

    let query = pairs(analyzer, &question.text)?;
    let words = matches(connection, "docs", &join(&query.bunsetsu, " OR "), n)?;
    let bm25_a = matches(connection, "pairs_a", &any_of(&query.a), n)?;
    let bm25_b = matches(connection, "pairs_b", &any_of(&query.b), n)?;
    // The section passes the question whole to each of its tables.
    let whole = quoted(&question.text);
    let section_words = matches(connection, "words_any", &whole, n)?;
    let section_pairs = matches(connection, "pairs_any", &whole, n)?;
    let section_particles = matches(connection, "particles_any", &whole, n)?;
    let common = |of_query: &BTreeSet<String>, of_candidate: &BTreeSet<String>| {
        of_query.intersection(of_candidate).count() as f64
    };
    let features = (0..n)
        .map(|i| Features {
            found: words[i].is_some(),
            words: words[i].unwrap_or(0.0),
            count_a: common(&query.a, &candidate_pairs[i].a),
            count_b: common(&query.b, &candidate_pairs[i].b),
            bm25_a: bm25_a[i].unwrap_or(0.0),
            bm25_b: bm25_b[i].unwrap_or(0.0),
            section_found: section_words[i].is_some(),
            section_words: section_words[i].unwrap_or(0.0),
            section_pairs: section_pairs[i].unwrap_or(0.0),
            section_particles: section_particles[i].unwrap_or(0.0),
        })
        .collect();
    Ok(Scored {
        features,
        relevant: question.candidates.iter().map(|c| c.relevant).collect(),
        ties: question
            .candidates
            .iter()
            .map(|c| fnv1a(&c.row_id))
            .collect(),
        has_pairs: (!query.a.is_empty(), !query.b.is_empty()),
    })
}

/// Scores the questions on all the cores, in their order. Each thread has an analyzer of its
/// own, and a connection to SQLite with tables of its own.
fn score_all(questions: &[Question]) -> Result<Vec<Scored>, Box<dyn Error>> {
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut results: Vec<Option<Scored>> = (0..questions.len()).map(|_| None).collect();
    std::thread::scope(|scope| -> Result<(), Box<dyn Error>> {
        let handles: Vec<_> = (0..workers)
            .map(|worker| {
                scope.spawn(move || -> Result<Vec<(usize, Scored)>, String> {
                    let analyzer = analyzer("ipadic").map_err(|error| error.to_string())?;
                    let connection = connect().map_err(|error| error.to_string())?;
                    let mut scored = Vec::new();
                    for (i, question) in questions.iter().enumerate() {
                        if i % workers == worker {
                            let question = score_question(&analyzer, &connection, question)
                                .map_err(|error| error.to_string())?;
                            scored.push((i, question));
                        }
                    }
                    Ok(scored)
                })
            })
            .collect();
        for handle in handles {
            let scored = handle.join().map_err(|_| "a worker panicked")??;
            for (i, question) in scored {
                results[i] = Some(question);
            }
        }
        Ok(())
    })?;
    Ok(results.into_iter().map(|result| result.unwrap()).collect())
}

/// A way to rank the candidates, with its weights for the pairs A and B.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// The score of the words.
    Words,
    /// The words, plus a constant for each pair A and each pair B.
    Constant(f64, f64),
    /// The words, plus the BM25 of the pairs A and B times a weight.
    Bm25(f64, f64),
    /// The words, times 1 plus a weight for each pair A and each pair B.
    Relative(f64, f64),
    /// The score of the words of the section "Index the pairs".
    SectionWords,
    /// The words of the section, plus its pairs and its pairs with a particle, each the BM25 of
    /// `query any` times a weight.
    Section(f64, f64),
}

impl Way {
    /// The score of a candidate.
    fn score(self, f: &Features) -> f64 {
        match self {
            Way::Words => f.words,
            Way::Constant(a, b) => f.words + a * f.count_a + b * f.count_b,
            Way::Bm25(a, b) => f.words + a * f.bm25_a + b * f.bm25_b,
            Way::Relative(a, b) => f.words * (1.0 + a * f.count_a + b * f.count_b),
            Way::SectionWords => f.section_words,
            Way::Section(a, b) => f.section_words + a * f.section_pairs + b * f.section_particles,
        }
    }

    /// Whether the words that the way ranks by find a candidate: those of the section for its
    /// ways, those of the example for the others.
    fn found(self, f: &Features) -> bool {
        match self {
            Way::SectionWords | Way::Section(..) => f.section_found,
            _ => f.found,
        }
    }

    /// The name of the way, for the output.
    fn name(self) -> &'static str {
        match self {
            Way::Words => "Words alone",
            Way::Constant(..) => "Words + constant per pair",
            Way::Bm25(..) => "Words + weight × BM25 of the pairs",
            Way::Relative(..) => "Words × (1 + weight per pair)",
            Way::SectionWords => "Words alone, `query any`",
            Way::Section(..) => "Words + weights × BM25 of the pairs, `query any`",
        }
    }

    /// The weights of the way, for the output.
    fn weights(self) -> String {
        match self {
            Way::Words | Way::SectionWords => "-".to_string(),
            Way::Constant(a, b) | Way::Bm25(a, b) | Way::Relative(a, b) => {
                format!("A {a}, B {b}")
            }
            Way::Section(a, b) => format!("pairs {a}, with a particle {b}"),
        }
    }
}

/// Whether each candidate is relevant, in the order that `way` ranks them: those that the query
/// of its words finds first ([`Way::found`]), by score, then by the key of the ties.
fn ranked(scored: &Scored, way: Way) -> Vec<bool> {
    let mut order: Vec<usize> = (0..scored.features.len()).collect();
    order.sort_by(|&i, &j| {
        let found = |k: usize| way.found(&scored.features[k]);
        found(j)
            .cmp(&found(i))
            .then_with(|| {
                way.score(&scored.features[j])
                    .total_cmp(&way.score(&scored.features[i]))
            })
            .then_with(|| scored.ties[i].cmp(&scored.ties[j]))
    });
    order.into_iter().map(|i| scored.relevant[i]).collect()
}

/// nDCG@10 with binary gains: the DCG of the first ten, over that of an ideal order.
fn ndcg_at_10(ranked: &[bool]) -> f64 {
    let dcg = |relevant: &mut dyn Iterator<Item = bool>| -> f64 {
        relevant
            .take(10)
            .enumerate()
            .filter(|(_, relevant)| *relevant)
            .map(|(i, _)| 1.0 / ((i + 2) as f64).log2())
            .sum()
    };
    let total = ranked.iter().filter(|relevant| **relevant).count();
    let ideal = dcg(&mut (0..ranked.len()).map(|i| i < total));
    if ideal == 0.0 {
        return 0.0;
    }
    dcg(&mut ranked.iter().copied()) / ideal
}

/// MRR@10: one over the place of the first relevant candidate in the first ten, or 0.
fn mrr_at_10(ranked: &[bool]) -> f64 {
    ranked
        .iter()
        .take(10)
        .position(|relevant| *relevant)
        .map_or(0.0, |i| 1.0 / (i + 1) as f64)
}

/// The mean of `values`.
fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

/// The nDCG@10 of each question, ranked by `way`.
fn ndcg_per_question(questions: &[Scored], way: Way) -> Vec<f64> {
    questions
        .iter()
        .map(|q| ndcg_at_10(&ranked(q, way)))
        .collect()
}

/// SplitMix64, a small generator of pseudo-random numbers with a fixed seed, so that the test
/// gives the same p-value from run to run.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
}

/// The two-sided p-value of a paired randomization test of the mean of `a - b`: each round flips
/// the sign of each difference at random.
fn randomization_test(a: &[f64], b: &[f64], rounds: usize) -> f64 {
    let differences: Vec<f64> = a.iter().zip(b).map(|(x, y)| x - y).collect();
    let observed = mean(&differences).abs();
    let mut random = SplitMix64(0x5eed);
    let mut as_extreme = 0;
    for _ in 0..rounds {
        let sum: f64 = differences
            .iter()
            .map(|d| if random.next() & 1 == 0 { *d } else { -*d })
            .sum();
        if (sum / differences.len() as f64).abs() >= observed - 1e-12 {
            as_extreme += 1;
        }
    }
    (as_extreme + 1) as f64 / (rounds + 1) as f64
}

/// The way of the family of `make` whose weights give the best mean nDCG@10 on `questions`, the
/// first on the grid among equals.
fn best(questions: &[Scored], grid: &[f64], make: fn(f64, f64) -> Way) -> (Way, f64) {
    let mut best = (make(grid[0], grid[0]), f64::MIN);
    for &a in grid {
        for &b in grid {
            let way = make(a, b);
            let value = mean(&ndcg_per_question(questions, way));
            if value > best.1 {
                best = (way, value);
            }
        }
    }
    best
}

/// Prints the numbers of a split: questions, candidates, relevant candidates, the candidates that
/// the words find and those of them that score near 0, and the questions and candidates with
/// pairs.
fn describe(name: &str, questions: &[Scored], seconds: f64) {
    let all = || questions.iter().flat_map(|q| q.features.iter());
    let relevant: usize = questions
        .iter()
        .map(|q| q.relevant.iter().filter(|r| **r).count())
        .sum();
    let found = all().filter(|f| f.found).count();
    let near_zero = all().filter(|f| f.found && f.words < NEAR_ZERO).count();
    let section_found = all().filter(|f| f.section_found).count();
    let section_near_zero = all()
        .filter(|f| f.section_found && f.section_words < NEAR_ZERO)
        .count();
    let with_a = questions.iter().filter(|q| q.has_pairs.0).count();
    let with_b = questions.iter().filter(|q| q.has_pairs.1).count();
    println!(
        "{name}: {} questions, {} candidates, {relevant} relevant, analyzed in {seconds:.0} s",
        questions.len(),
        all().count()
    );
    println!(
        "  candidates found by the words: {found}, of which scored below {NEAR_ZERO} by the words: {near_zero}"
    );
    println!(
        "  candidates found by the words of the section: {section_found}, of which scored below {NEAR_ZERO} by them: {section_near_zero}"
    );
    println!(
        "  questions with a pair A: {with_a}, with a pair B: {with_b}; candidates with a pair A of their question: {}, with a pair B: {}",
        all().filter(|f| f.count_a > 0.0).count(),
        all().filter(|f| f.count_b > 0.0).count()
    );
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        return Err("usage: lindera-sqlite-eval <dev.parquet> <test.parquet>".into());
    }
    if std::env::var_os("LINDERA_SQLITE_LIB_DIR").is_none() || !extension_path().exists() {
        return Err(
            "set LINDERA_SQLITE_LIB_DIR to the directory of the extension built with the features embed-ipadic and embed-dependency-ipadic"
                .into(),
        );
    }
    // The tables are created once here, so that an extension without IPADIC or its model fails
    // before the threads start.
    connect()?;

    let mut splits = Vec::new();
    for (name, path) in [("dev", &args[1]), ("test", &args[2])] {
        let questions = read_questions(Path::new(path))?;
        let start = Instant::now();
        let scored = score_all(&questions)?;
        describe(name, &scored, start.elapsed().as_secs_f64());
        splits.push(scored);
    }
    let (dev, test) = (&splits[0], &splits[1]);

    println!();
    println!("The example:");
    print_table(
        dev,
        test,
        &[
            best(dev, &CONSTANTS, Way::Constant),
            best(dev, &BM25_WEIGHTS, Way::Bm25),
            best(dev, &RELATIVE_WEIGHTS, Way::Relative),
        ],
        Way::Words,
        (FORMER, "the example"),
    );
    println!();
    println!("The section \"Index the pairs\":");
    print_table(
        dev,
        test,
        &[best(dev, &BM25_WEIGHTS, Way::Section)],
        Way::SectionWords,
        (SECTION_FORMER, "the section"),
    );
    Ok(())
}

/// Prints a table of ways: `words`, the words alone, then each way of `chosen` with its weights
/// and its nDCG@10 on dev, then the former weights `former.0` of `former.1`, each with its
/// nDCG@10 and MRR@10 on test and the p-value of the randomization test against `words`.
fn print_table(
    dev: &[Scored],
    test: &[Scored],
    chosen: &[(Way, f64)],
    words: Way,
    former: (Way, &str),
) {
    let baseline = ndcg_per_question(test, words);
    println!(
        "| Way | Weights | nDCG@10 on dev | nDCG@10 on test | MRR@10 on test | p against the words alone |"
    );
    println!("| --- | --- | --- | --- | --- | --- |");
    let rows = [(words, Some(mean(&ndcg_per_question(dev, words))))]
        .into_iter()
        .chain(
            chosen
                .iter()
                .map(|&(way, dev_value)| (way, Some(dev_value))),
        )
        .chain([(former.0, None)]);
    for (way, dev_value) in rows {
        let ndcg = ndcg_per_question(test, way);
        let mrr: Vec<f64> = test.iter().map(|q| mrr_at_10(&ranked(q, way))).collect();
        let p = if way == words {
            "-".to_string()
        } else {
            format!("{:.4}", randomization_test(&ndcg, &baseline, ROUNDS))
        };
        let name = match dev_value {
            Some(_) => way.name().to_string(),
            None => format!("{}, the former weights of {}", way.name(), former.1),
        };
        let dev_value = dev_value.map_or("-".to_string(), |v| format!("{v:.4}"));
        println!(
            "| {name} | {} | {dev_value} | {:.4} | {:.4} | {p} |",
            way.weights(),
            mean(&ndcg),
            mean(&mrr)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use lindera_sqlite_examples::{documents, queries};

    #[test]
    fn test_ndcg_at_10() {
        // All the relevant ones first.
        assert_eq!(ndcg_at_10(&[true, true, false, false]), 1.0);
        // None relevant.
        assert_eq!(ndcg_at_10(&[false, false]), 0.0);
        // One relevant, second: DCG 1/log2(3), ideal 1.
        let value = ndcg_at_10(&[false, true, false]);
        assert!((value - 1.0 / 3f64.log2()).abs() < 1e-12, "{value}");
        // Two relevant, first and third: (1 + 1/log2(4)) / (1 + 1/log2(3)).
        let value = ndcg_at_10(&[true, false, true]);
        let expected = (1.0 + 0.5) / (1.0 + 1.0 / 3f64.log2());
        assert!((value - expected).abs() < 1e-12, "{value}");
        // A relevant one after the tenth counts in the ideal order only.
        let mut ranked = vec![false; 11];
        ranked[10] = true;
        assert_eq!(ndcg_at_10(&ranked), 0.0);
    }

    #[test]
    fn test_mrr_at_10() {
        assert_eq!(mrr_at_10(&[true, false]), 1.0);
        assert_eq!(mrr_at_10(&[false, false, true]), 1.0 / 3.0);
        let mut ranked = vec![false; 11];
        ranked[10] = true;
        assert_eq!(mrr_at_10(&ranked), 0.0);
    }

    #[test]
    fn test_randomization_test() {
        // No difference: every round is as extreme.
        let a = vec![0.5; 20];
        assert_eq!(randomization_test(&a, &a, 1000), 1.0);
        // The same large difference for each of 20 questions: only the rounds that keep every
        // sign, or flip every one, are as extreme, so p is near 2 / 2^20.
        let b = vec![0.0; 20];
        let p = randomization_test(&a, &b, 1000);
        assert!(p < 0.01, "{p}");
    }

    #[test]
    fn test_ranked_puts_found_first_and_breaks_ties_by_key() {
        let found = |words| Features {
            found: true,
            words,
            ..Features::default()
        };
        let scored = Scored {
            features: vec![Features::default(), found(1.0), found(1.0), found(2.0)],
            relevant: vec![true, false, true, false],
            ties: vec![0, 9, 3, 5],
            has_pairs: (false, false),
        };
        // 3 (2.0), then 2 and 1 (1.0, by the keys 3 and 9), then 0, which is not found.
        assert_eq!(ranked(&scored, Way::Words), [false, true, false, true]);

        // A candidate that the words do not find stays last, though its pairs would give it the
        // best score, and one that they find with a score of 0 stays above it.
        let scored = Scored {
            features: vec![
                Features {
                    count_b: 3.0,
                    ..Features::default()
                },
                found(0.0),
                found(2.0),
            ],
            relevant: vec![true, false, false],
            ties: vec![0, 1, 2],
            has_pairs: (false, true),
        };
        assert_eq!(
            ranked(&scored, Way::Constant(1.0, 1.0)),
            [false, false, true]
        );
    }

    #[test]
    fn test_way_scores() {
        let f = Features {
            found: true,
            words: 2.0,
            count_a: 1.0,
            count_b: 2.0,
            bm25_a: 0.5,
            bm25_b: 0.25,
            section_found: true,
            section_words: 3.0,
            section_pairs: 0.5,
            section_particles: 0.25,
        };
        assert_eq!(Way::Words.score(&f), 2.0);
        assert_eq!(Way::Constant(1.0, 2.0).score(&f), 2.0 + 1.0 + 4.0);
        assert_eq!(Way::Bm25(2.0, 4.0).score(&f), 2.0 + 1.0 + 1.0);
        assert_eq!(Way::Relative(0.5, 0.25).score(&f), 2.0 * (1.0 + 0.5 + 0.5));
        assert_eq!(Way::SectionWords.score(&f), 3.0);
        assert_eq!(Way::Section(2.0, 4.0).score(&f), 3.0 + 1.0 + 1.0);
    }

    #[test]
    fn test_the_ways_of_the_section_rank_by_its_own_words() {
        // Candidate 0 has the words of the example, and the best pairs of the section, but not
        // its words: the section does not find it, and puts it last.
        let scored = Scored {
            features: vec![
                Features {
                    found: true,
                    words: 5.0,
                    section_pairs: 9.0,
                    ..Features::default()
                },
                Features {
                    found: true,
                    words: 1.0,
                    section_found: true,
                    section_words: 1.0,
                    ..Features::default()
                },
            ],
            relevant: vec![true, false],
            ties: vec![0, 1],
            has_pairs: (true, true),
        };
        assert_eq!(ranked(&scored, Way::Words), [true, false]);
        assert_eq!(ranked(&scored, Way::SectionWords), [false, true]);
        assert_eq!(ranked(&scored, Way::Section(1.0, 1.0)), [false, true]);
    }

    #[test]
    fn test_a_pair_is_one_token_of_unicode61() {
        // unicode61 splits the text of a pair at `・`; its token is kept whole.
        let pair = "ガーデン・パーティー>開く";
        assert_eq!(token(pair).len(), 16);
        assert!(token(pair).bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(token(pair), token("ガーデン>開く"));

        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE VIRTUAL TABLE pairs_a USING fts5(pairs, content = '', tokenize = 'unicode61');
                 CREATE VIRTUAL TABLE terms USING fts5vocab(pairs_a, 'row');",
            )
            .unwrap();
        let of_document: BTreeSet<String> = [pair, "人/を>噛む"].map(String::from).into();
        connection
            .execute(
                "INSERT INTO pairs_a (rowid, pairs) VALUES (1, ?1)",
                [tokens(&of_document)],
            )
            .unwrap();
        let terms: Vec<String> = connection
            .prepare("SELECT term FROM terms ORDER BY term")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let mut expected: Vec<String> = of_document.iter().map(|p| token(p)).collect();
        expected.sort();
        assert_eq!(terms, expected);

        let of_query: BTreeSet<String> = [pair].map(String::from).into();
        let found = matches(&connection, "pairs_a", &any_of(&of_query), 1).unwrap();
        assert!(found[0].is_some());
    }

    /// The features of the 20 documents of the example for Q1, which agree with the outputs of
    /// the example and of the section "Index the pairs" in `docs/src/guide/dependency_pairs.md`.
    /// It needs the extension, built with IPADIC and its model of dependencies, in
    /// `LINDERA_SQLITE_LIB_DIR`: `make test-features` builds it so and runs the tests of `eval` on
    /// it.
    #[test]
    fn test_features_agree_with_the_example() {
        let documents = documents();
        let question = Question {
            text: queries()[0].1.to_string(),
            candidates: documents
                .iter()
                .map(|(name, text)| Candidate {
                    row_id: name.to_string(),
                    text: text.to_string(),
                    relevant: name.starts_with('A'),
                })
                .collect(),
        };
        let analyzer = analyzer("ipadic").unwrap();
        let connection = connect().unwrap();
        let scored = score_question(&analyzer, &connection, &question).unwrap();
        let of = |name: &str| {
            let position = documents.iter().position(|(n, _)| *n == name).unwrap();
            scored.features[position]
        };
        let rounded = |value: f64| (value * 100.0).round() / 100.0;

        // The scores of OR in the output of the example.
        assert_eq!(rounded(of("A1").words), 1.96);
        assert_eq!(rounded(of("A5").words), 1.75);
        assert_eq!(rounded(of("A8").words), 0.74);
        // The pairs of Q1 that each has: A1 all four, A3 the two A, A7 one of each.
        assert_eq!((of("A1").count_a, of("A1").count_b), (2.0, 2.0));
        assert_eq!((of("A3").count_a, of("A3").count_b), (2.0, 0.0));
        assert_eq!((of("A7").count_a, of("A7").count_b), (1.0, 1.0));
        // OR + pairs with the former weights: 1.96 + 2 × 1.0 + 2 × 2.0.
        assert_eq!(rounded(FORMER.score(&of("A1"))), 7.96);
        // The other groups have no word of Q1.
        assert!(!of("B1").found && !of("C1").found);
        assert!(of("A1").bm25_b > 0.0 && of("A3").bm25_b == 0.0);

        // The scores of the words, the pairs and the pairs with a particle in the output of the
        // section, and its total with the former weights: the pairs once and the others twice.
        let section = |name: &str| {
            let f = of(name);
            (
                rounded(f.section_words),
                rounded(f.section_pairs),
                rounded(f.section_particles),
            )
        };
        assert_eq!(section("A1"), (0.64, 0.88, 1.84));
        assert_eq!(section("A3"), (0.64, 0.88, 0.0));
        assert_eq!(section("A5"), (0.53, 0.88, 0.0));
        assert_eq!(section("A8"), (0.49, 0.0, 0.0));
        assert_eq!(rounded(SECTION_FORMER.score(&of("A1"))), 5.21);
        assert!(of("A1").section_found && !of("B1").section_found);
    }
}
