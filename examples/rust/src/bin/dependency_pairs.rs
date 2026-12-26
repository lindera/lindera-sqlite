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
//! `examples/rust/README.md` shows the output and how to read it. The first
//! argument chooses the dictionary, `ipadic` (the default) or `unidic`. The
//! extension has to embed the
//! dictionary, and the build of the example the dictionary and its model. From
//! the root of the repository, run it with IPADIC:
//!
//! ```shell
//! make debug FEATURES=embed-ipadic
//! LINDERA_SQLITE_LIB_DIR=$PWD/target/debug cargo run \
//!     --manifest-path examples/rust/Cargo.toml --bin dependency_pairs \
//!     --features=embed-ipadic,embed-dependency-ipadic
//! ```
//!
//! or with UniDic:
//!
//! ```shell
//! make debug FEATURES=embed-unidic
//! LINDERA_SQLITE_LIB_DIR=$PWD/target/debug cargo run \
//!     --manifest-path examples/rust/Cargo.toml --bin dependency_pairs \
//!     --features=embed-unidic,embed-dependency-unidic -- unidic
//! ```

use std::collections::BTreeMap;
use std::error::Error;
use std::path::PathBuf;

use lindera_sqlite_examples::pairs::{Pairs, analyzer, pairs};
use lindera_sqlite_examples::{documents, join, open_with_extension, queries, quoted};
use rusqlite::{Connection, params};

/// The boost for each pair A of the query that a document has.
///
/// The weights are those with the best nDCG@10 on the split dev of JQaRA, with
/// FTS5, among those that `eval/` tries (the page "Measuring the Weights" of
/// the documentation): the pairs A raise the documents, and the pairs B, which add
/// the particle, add little to them.
const WEIGHT_A: f64 = 1.0;

/// The boost for each pair B of the query that a document has, on top of that
/// of its pair A. See [`WEIGHT_A`].
const WEIGHT_B: f64 = 0.05;

/// The dictionaries that the example runs with, the first being the default.
///
/// Each is named as in `embedded://<name>`, in the features `embed-<name>` and
/// `embed-dependency-<name>`, and in `examples/<name>.yml`, the configuration
/// of `lindera_tokenizer` for the examples.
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
    /// The heading of the way in the output: its name and what it is for, in
    /// the words of the example of lindera-tantivy. That of [`Way::WithPairB`]
    /// names the pairs B of the query, `pairs`.
    fn label(self, pairs: &Pairs) -> String {
        match self {
            Way::Any => "OR: every document on the subject".to_string(),
            Way::All => "AND: every word, in any relation".to_string(),
            Way::Phrase => "phrase: the text of the query itself".to_string(),
            Way::WithPairs => format!(
                "OR + pairs: the same relations first; +{WEIGHT_A} a pair A, +{WEIGHT_B} a pair B"
            ),
            Way::WithPairB => format!(
                "OR, a pair B: only the documents where a word has the role of the query ({})",
                pairs
                    .b
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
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
        .join("..")
        .join(format!("{name}.yml"));
    // SAFETY: No other thread runs yet, and the extension, which reads the
    // variable, is not loaded yet.
    unsafe {
        std::env::set_var("LINDERA_CONFIG_FILE", &config);
    }

    // The tokenizer of Lindera that analyzes the dependencies, with the model
    // for the dictionary that the feature embed-dependency-<name> embeds.
    let analyzer = analyzer(&name).map_err(|error| {
        format!(
            "{error} (build the example with the features embed-{name} and embed-dependency-{name})"
        )
    })?;

    let connection = open_with_extension();
    connection.execute_batch(SCHEMA).map_err(|error| {
        format!(
            "{error}: the extension could not load {} (build it with the feature embed-{name})",
            config.display()
        )
    })?;

    println!("## Documents");
    let mut document_pairs = BTreeMap::new();
    for (rowid, (name, body)) in (1..).zip(documents()) {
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
    for (rowid, (name, text, intent)) in (1..).zip(queries()) {
        let pairs = pairs(&analyzer, text)?;
        let words = words(&connection, rowid, text)?;
        println!("{name} {text}");
        println!("   intent: {intent}");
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
                println!("   [{}]", way.label(&pairs));
            } else {
                println!("   [{}] {query}", way.label(&pairs));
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
