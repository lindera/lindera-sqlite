//! Search with dependency pairs, next to other ways to query the same index:
//! the dependencies that the token filter `japanese_dependency` finds, kept as
//! pairs of words in a table of their own, boost or select the documents of a
//! query.
//!
//! A tokenizer of FTS5 passes only the text and the offsets of each token to
//! SQLite, so the dependencies cannot reach an index through
//! `lindera_tokenizer`. This example calls Lindera itself to make pairs of words
//! from the dependencies, and keeps them in a second table. It runs each query
//! in five ways (see [`Way`]): with any of its words, with all of them, as a
//! phrase, with a constant added to the score of a document for each pair of
//! the query that the document has, and with a pair of the query as a
//! condition. lindera-tantivy has an example of the same kind,
//! `examples/dependency_pairs.rs`.
//!
//! The section "Search with dependency pairs" of the README shows the output and
//! how to read it. The first argument chooses the dictionary, `ipadic` (the
//! default) or `unidic`. The extension has to embed the dictionary, and the
//! build of the example the dictionary and its model. From the root of the
//! repository, run it with IPADIC:
//!
//! ```shell
//! make dependency-pairs
//! ```
//!
//! or with UniDic:
//!
//! ```shell
//! make dependency-pairs DICTIONARY=unidic
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::PathBuf;

use lindera::analysis::token_filter::BoxTokenFilter;
use lindera::analysis::token_filter::japanese_dependency::JapaneseDependencyTokenFilter;
use lindera::analysis::tokenizer::Tokenizer;
use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use lindera::token::{BunsetsuRole, Token};
use lindera_sqlite_e2e::open_with_extension;
use rusqlite::{Connection, params};

/// The documents: a group for each query, A for Q1, B for Q2 and C for Q3.
///
/// Each group has the text of its query, the same meaning in other words, and
/// the words of the query in other relations, or some of them, so that the ways
/// to query find different documents. The groups are on different subjects:
/// each word of a query is in less than half of the documents, and FTS5 floors
/// the IDF of a word that half of them or more have.
const DOCUMENTS: [(&str, &str); 20] = [
    // The same sentence, the same in another word order, the roles reversed,
    // a relative clause, the passive, every word in another event, no 犬, and
    // 犬 alone.
    ("A1", "犬が人を噛んだ。"),
    ("A2", "人を犬が噛んだ。"),
    ("A3", "人が犬を噛んだ。"),
    ("A4", "犬が噛んだ人が病院に運ばれた。"),
    ("A5", "人が犬に噛まれた。"),
    ("A6", "犬と遊んだ人が猫に噛まれた。"),
    ("A7", "猫が人を噛んだ。"),
    ("A8", "犬が吠えた。"),
    // The same phrase, the same in another word order, every word with 近い
    // on another word, 近く in place of 近い, no ホテル, and ホテル alone.
    ("B1", "駅に近いホテルに泊まった。"),
    ("B2", "そのホテルは駅に近い。"),
    ("B3", "駅から遠いが海に近いホテルだ。"),
    ("B4", "駅の近くのホテルを探した。"),
    ("B5", "駅に近い公園で遊んだ。"),
    ("B6", "ホテルの朝食がおいしい。"),
    // The same phrase, the same in another word order, a means, the negation,
    // every word in another relation, and 効く in place of 治す.
    ("C1", "頭痛を治す薬を買った。"),
    ("C2", "この薬は頭痛を治す。"),
    ("C3", "薬で頭痛を治した。"),
    ("C4", "頭痛は治さずに放置した。薬は嫌いだ。"),
    ("C5", "この薬を飲むと頭痛になることがある。"),
    ("C6", "頭痛に効く薬を探した。"),
];

/// The queries, as a user would type them: without 。 at the end.
const QUERIES: [(&str, &str); 3] = [
    ("Q1", "犬が人を噛んだ"),
    ("Q2", "駅に近いホテル"),
    ("Q3", "頭痛を治す薬"),
];

/// The boost for each pair A of the query that a document has.
const WEIGHT_A: f64 = 1.0;

/// The boost for each pair B of the query that a document has. B names the
/// particle, which tells the subject from the object, so it weighs more.
const WEIGHT_B: f64 = 2.0;

/// The dictionaries that the example runs with, the first being the default.
///
/// Each is named as in `embedded://<name>`, in the features `embed-<name>` and
/// `embed-dependency-<name>`, and in `<name>.yml`, the configuration of
/// `lindera_tokenizer` next to this file.
const DICTIONARIES: [&str; 2] = ["ipadic", "unidic"];

/// The tables: the text of the documents, their pairs, and the queries, whose
/// words `query_terms` lists as FTS5 indexes them in the table of the text.
const SCHEMA: &str = "
    CREATE VIRTUAL TABLE docs USING fts5(name UNINDEXED, text, tokenize = 'lindera_tokenizer');
    CREATE TABLE doc_pairs (
        pair TEXT NOT NULL,
        doc INTEGER NOT NULL,
        PRIMARY KEY (pair, doc)
    ) WITHOUT ROWID;
    CREATE VIRTUAL TABLE queries USING fts5(text, tokenize = 'lindera_tokenizer');
    CREATE VIRTUAL TABLE query_terms USING fts5vocab(queries, 'instance');
    CREATE TEMP TABLE query_pairs (pair TEXT NOT NULL, kind TEXT NOT NULL, weight REAL NOT NULL);
";

/// The documents that `?1`, an FTS5 query of the words, finds, with the score
/// of their words, the score with the boost of the pairs in `query_pairs` that
/// they have, and those pairs. [`rank`] adds the condition of a [`Way`] and the
/// order.
const RANKING: &str = "
    WITH boosts AS (
        SELECT doc_pairs.doc AS doc,
               sum(query_pairs.weight) AS boost,
               group_concat(query_pairs.pair, ' ' ORDER BY query_pairs.kind, query_pairs.pair)
                   AS matched
        FROM query_pairs JOIN doc_pairs ON doc_pairs.pair = query_pairs.pair
        GROUP BY doc_pairs.doc
    )
    SELECT docs.name,
           docs.text,
           -bm25(docs) AS by_words,
           -bm25(docs) + coalesce(boosts.boost, 0.0) AS with_pairs,
           coalesce(boosts.matched, '') AS matched
    FROM docs LEFT JOIN boosts ON boosts.doc = docs.rowid
    WHERE docs MATCH ?1
";

/// The condition of [`Way::WithPairB`] on [`RANKING`]: the document has a pair
/// B of the query.
const WITH_PAIR_B: &str = "
    AND EXISTS (
        SELECT 1
        FROM query_pairs JOIN doc_pairs ON doc_pairs.pair = query_pairs.pair
        WHERE query_pairs.kind = 'B' AND doc_pairs.doc = docs.rowid
    )
";

/// A way to query the documents. Each scores a document by `-bm25()` of its
/// words, but [`Way::WithPairs`], and orders the documents of the same score
/// as they were added.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// The documents with any of the words of the query.
    Any,
    /// The documents with all of them.
    All,
    /// The documents with them in the order of the query, next to each other.
    Phrase,
    /// The documents of [`Way::Any`], with [`WEIGHT_A`] added to the score for
    /// each pair A of the query that a document has, and [`WEIGHT_B`] for each
    /// pair B.
    WithPairs,
    /// The documents of [`Way::Any`] that have a pair B of the query.
    WithPairB,
}

/// The ways, in the order of the output.
const WAYS: [Way; 5] = [
    Way::Any,
    Way::All,
    Way::Phrase,
    Way::WithPairs,
    Way::WithPairB,
];

impl Way {
    /// The heading of the way in the output.
    fn label(self) -> String {
        match self {
            Way::Any => "OR: any of the words".to_string(),
            Way::All => "AND: all the words".to_string(),
            Way::Phrase => "phrase: the words in order, next to each other".to_string(),
            Way::WithPairs => format!(
                "OR + pairs: OR, plus {WEIGHT_A:.1} for each pair A and {WEIGHT_B:.1} for each pair B"
            ),
            Way::WithPairB => {
                "OR, a pair B: OR, only the documents with a pair B of the query".to_string()
            }
        }
    }

    /// The FTS5 query of the way for the query `text`, whose bunsetsu are
    /// `bunsetsu`.
    fn fts5_query(self, text: &str, bunsetsu: &[String]) -> String {
        match self {
            Way::All => join(bunsetsu, " AND "),
            Way::Phrase => quoted(text),
            Way::Any | Way::WithPairs | Way::WithPairB => join(bunsetsu, " OR "),
        }
    }

    /// Whether the way uses the pairs, whose matches the output shows.
    fn uses_pairs(self) -> bool {
        matches!(self, Way::WithPairs | Way::WithPairB)
    }
}

/// A bunsetsu of a text.
struct Bunsetsu {
    /// The surfaces of its tokens.
    text: String,
    /// The number of the bunsetsu it depends on, in the same sentence.
    head: Option<u32>,
    /// The base form of its head word.
    word: Option<String>,
    /// Its function word, when that is a particle.
    particle: Option<String>,
}

/// The dependency pairs of a text.
struct Pairs {
    /// `<word>><head word>`, such as `頭痛>治す`.
    a: BTreeSet<String>,
    /// `<word>/<particle>><head word>`, such as `頭痛/を>治す`.
    b: BTreeSet<String>,
    /// Each bunsetsu and the one it depends on, as `頭痛を→治す`, for the output.
    arcs: Vec<String>,
    /// The text of each bunsetsu, as `頭痛を`, in the order of the text.
    bunsetsu: Vec<String>,
}

impl Pairs {
    /// The pairs A and B.
    fn terms(&self) -> impl Iterator<Item = &String> {
        self.a.iter().chain(self.b.iter())
    }
}

/// A document that a query finds, in a ranking.
struct Ranked {
    /// The name of the document, such as `A1`.
    name: String,
    /// Its text.
    text: String,
    /// Its score in the ranking.
    score: f64,
    /// The pairs of the query that it has, A then B.
    matched: String,
}

/// The base form of `token`, as the token filter `japanese_base_form` makes it
/// for the table of the text: the column `base_form` (IPADIC), replaced by the
/// column `orthographic_base_form` (UniDic) when the token has it, and the
/// surface for an unknown word or a word with neither. The words of the pairs
/// are then those of the table of the text.
fn base_form(token: &mut Token<'_>) -> String {
    let mut form = token.surface.to_string();
    if token.word_id.is_unknown() {
        return form;
    }
    for column in ["base_form", "orthographic_base_form"] {
        if let Some(value) = token.get(column)
            && value != "*"
        {
            form = value.to_string();
        }
    }
    form
}

/// Makes the dependency pairs of `text` with `analyzer`, a tokenizer that
/// has the token filter `japanese_dependency`.
///
/// The tokens are grouped into bunsetsu by `Token::dependency()`. The word of
/// a bunsetsu is the [`base_form`] of its head word, and its particle the
/// surface of its function word when that is a particle (助詞). Each
/// bunsetsu that depends on another gives a pair A of its word and the word
/// of its head, and a pair B with its particle too, when it has one.
fn pairs(analyzer: &Tokenizer, text: &str) -> Result<Pairs, Box<dyn Error>> {
    let mut tokens = analyzer.tokenize(text)?;
    let mut bunsetsu: BTreeMap<(u32, u32), Bunsetsu> = BTreeMap::new();
    for token in tokens.iter_mut() {
        let dependency = token
            .dependency()
            .ok_or("japanese_dependency did not analyze the text")?
            .clone();
        let surface = token.surface.to_string();
        let part_of_speech = token.get("part_of_speech").unwrap_or_default().to_string();
        let base_form = base_form(token);
        let entry = bunsetsu
            .entry((dependency.sentence, dependency.bunsetsu))
            .or_insert_with(|| Bunsetsu {
                text: String::new(),
                head: dependency.head,
                word: None,
                particle: None,
            });
        entry.text.push_str(&surface);
        match dependency.role {
            BunsetsuRole::Head | BunsetsuRole::HeadAndFunction => entry.word = Some(base_form),
            BunsetsuRole::Function if part_of_speech == "助詞" => entry.particle = Some(surface),
            _ => {}
        }
    }

    let mut pairs = Pairs {
        a: BTreeSet::new(),
        b: BTreeSet::new(),
        arcs: Vec::new(),
        bunsetsu: Vec::new(),
    };
    for (&(sentence, _), dependent) in &bunsetsu {
        let head = dependent
            .head
            .and_then(|number| bunsetsu.get(&(sentence, number)));
        pairs.bunsetsu.push(dependent.text.clone());
        pairs.arcs.push(format!(
            "{}→{}",
            dependent.text,
            head.map_or("(root)", |head| head.text.as_str())
        ));
        if let (Some(head), Some(word)) = (head, &dependent.word)
            && let Some(head_word) = &head.word
        {
            pairs.a.insert(format!("{word}>{head_word}"));
            if let Some(particle) = &dependent.particle {
                pairs.b.insert(format!("{word}/{particle}>{head_word}"));
            }
        }
    }
    Ok(pairs)
}

/// Joins the pairs of a set with spaces, for the output.
fn joined<'a>(pairs: impl IntoIterator<Item = &'a String>) -> String {
    pairs
        .into_iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words of the query `text`, as `lindera_tokenizer` indexes them in the
/// table of the text, in their order in `text`. FTS5 analyzes `text` in the
/// table `queries`, under the row ID `rowid`, and `query_terms` lists them.
fn words(connection: &Connection, rowid: i64, text: &str) -> rusqlite::Result<Vec<String>> {
    connection.execute(
        "INSERT INTO queries (rowid, text) VALUES (?1, ?2)",
        params![rowid, text],
    )?;
    let mut statement =
        connection.prepare("SELECT term FROM query_terms WHERE doc = ?1 ORDER BY offset")?;
    statement.query_map([rowid], |row| row.get(0))?.collect()
}

/// `text` as a string of an FTS5 query, in double quotes.
///
/// FTS5 analyzes the string with the tokenizer of the table, as it does the
/// text of a document, and finds the documents with its words in its order,
/// next to each other: a phrase. A token that the tokenizer drops, such as a
/// particle, leaves no gap, so 市販の薬 finds 市販薬の.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// An FTS5 query of `texts`, each [`quoted`], joined by `operator`, ` OR ` or
/// ` AND `.
///
/// The strings are the bunsetsu of the query as they are written, and not its
/// words: a base form alone can be analyzed as another word. 嫌い, the base
/// form of 嫌いだ, is 嫌う when it stands alone, while 嫌いだ。 gives 嫌い. A
/// string without a word, such as 。, finds no document.
fn join(texts: &[String], operator: &str) -> String {
    texts
        .iter()
        .map(|text| quoted(text))
        .collect::<Vec<_>>()
        .join(operator)
}

/// The documents that `query`, the FTS5 query of `way`, finds, best first.
fn rank(connection: &Connection, query: &str, way: Way) -> rusqlite::Result<Vec<Ranked>> {
    let score = if way == Way::WithPairs {
        "with_pairs"
    } else {
        "by_words"
    };
    let condition = if way == Way::WithPairB {
        WITH_PAIR_B
    } else {
        ""
    };
    let mut statement = connection.prepare(&format!(
        "{RANKING} {condition} ORDER BY {score} DESC, docs.rowid"
    ))?;
    statement
        .query_map([query], |row| {
            Ok(Ranked {
                name: row.get("name")?,
                text: row.get("text")?,
                score: row.get(score)?,
                matched: row.get("matched")?,
            })
        })?
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    // The dictionary that the first argument names, IPADIC without one.
    let name = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DICTIONARIES[0].to_string());
    if !DICTIONARIES.contains(&name.as_str()) {
        return Err(format!(
            "unknown dictionary {name}: choose one of {}",
            DICTIONARIES.join(", ")
        )
        .into());
    }

    // The configuration of lindera_tokenizer for the table of the text, which
    // the extension reads from LINDERA_CONFIG_FILE when a table is created.
    let config = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("dependency_pairs")
        .join(format!("{name}.yml"));
    // SAFETY: No other thread runs yet, and the extension, which reads the
    // variable, is not loaded yet.
    unsafe {
        std::env::set_var("LINDERA_CONFIG_FILE", &config);
    }

    // The tokenizer of Lindera that analyzes the dependencies, with the model
    // for the dictionary that the feature embed-dependency-<name> embeds.
    let with_features = |error: lindera::error::LinderaError| {
        format!(
            "{error} (build the example with the features embed-{name} and embed-dependency-{name})"
        )
    };
    let mut analyzer = Tokenizer::new(Segmenter::new(
        Mode::Normal,
        load_dictionary(&format!("embedded://{name}")).map_err(with_features)?,
        None,
    ));
    analyzer.append_token_filter(BoxTokenFilter::from(
        JapaneseDependencyTokenFilter::from_embedded(&name).map_err(with_features)?,
    ));

    let connection = open_with_extension();
    connection.execute_batch(SCHEMA).map_err(|error| {
        format!(
            "{error}: the extension could not load {} (build it with the feature embed-{name})",
            config.display()
        )
    })?;

    println!("## Documents");
    let mut document_pairs = BTreeMap::new();
    for (rowid, (name, body)) in (1..).zip(DOCUMENTS) {
        let pairs = pairs(&analyzer, body)?;
        println!("{name} {body}");
        println!("   bunsetsu: {}", pairs.arcs.join("  "));
        println!("   A: {}", joined(&pairs.a));
        println!("   B: {}", joined(&pairs.b));
        connection.execute(
            "INSERT INTO docs (rowid, name, text) VALUES (?1, ?2, ?3)",
            params![rowid, name, body],
        )?;
        for pair in pairs.terms() {
            connection.execute(
                "INSERT OR IGNORE INTO doc_pairs (pair, doc) VALUES (?1, ?2)",
                params![pair, rowid],
            )?;
        }
        document_pairs.insert(name, pairs);
    }

    println!();
    println!("## Queries");
    for (rowid, (name, text)) in (1..).zip(QUERIES) {
        let pairs = pairs(&analyzer, text)?;
        let words = words(&connection, rowid, text)?;
        println!("{name} {text}");
        println!("   bunsetsu: {}", pairs.arcs.join("  "));
        println!("   words: {}", words.join(" "));
        println!("   A: {}", joined(&pairs.a));
        println!("   B: {}", joined(&pairs.b));

        connection.execute("DELETE FROM query_pairs", [])?;
        for (kind, terms, weight) in [("A", &pairs.a, WEIGHT_A), ("B", &pairs.b, WEIGHT_B)] {
            for term in terms {
                connection.execute(
                    "INSERT INTO query_pairs (pair, kind, weight) VALUES (?1, ?2, ?3)",
                    params![term, kind, weight],
                )?;
            }
        }

        // Each way, with its FTS5 query when it is one of the words alone,
        // and the documents it finds, with the pairs of the query that they
        // have when it uses the pairs. The pairs reorder or select the
        // documents of OR, and add none.
        for way in WAYS {
            let query = way.fts5_query(text, &pairs.bunsetsu);
            if way.uses_pairs() {
                println!("   [{}]", way.label());
            } else {
                println!("   [{}] {query}", way.label());
            }
            let ranked = rank(&connection, &query, way)?;
            if ranked.is_empty() {
                println!("      (no document)");
            }
            for (place, document) in (1..).zip(&ranked) {
                let matched = if way.uses_pairs() && !document.matched.is_empty() {
                    format!("  ({})", document.matched)
                } else {
                    String::new()
                };
                println!(
                    "      {place}. {:5.2}  {} {}{matched}",
                    document.score, document.name, document.text
                );
            }
        }
    }
    Ok(())
}
