//! The code that the examples of lindera-sqlite in Rust (`src/bin/`) share with the measurement in
//! `eval/` and the end-to-end test of the section "Index the pairs" of the documentation: the
//! documents and the queries that the examples search, read from `examples/documents.tsv` and
//! `examples/queries.tsv`, which the example in Python reads too; how FTS5 queries are written for
//! them; and how to open SQLite with the extension. With the feature `dependency`, [`pairs`] makes
//! the dependency pairs of a text.
//!
//! The extension is the one built from this repository, which `LINDERA_SQLITE_LIB_DIR` names the
//! directory of, such as `target/debug`.

use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::env::var_os;
use std::path::PathBuf;

use rusqlite::Connection;

#[cfg(feature = "dependency")]
pub mod pairs;

/// The documents, `examples/documents.tsv`: a name and a text on each line, after a header.
const DOCUMENTS: &str = include_str!("../../documents.tsv");

/// The queries, `examples/queries.tsv`: a name, a text and an intent on each line, after a header.
const QUERIES: &str = include_str!("../../queries.tsv");

/// The rows of `tsv`, after its header, each of `N` fields separated by tabs.
///
/// # Panics
///
/// Panics on a row that does not have `N` fields.
pub fn rows<const N: usize>(tsv: &'static str) -> Vec<[&'static str; N]> {
    tsv.lines()
        .skip(1)
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .unwrap_or_else(|fields: Vec<&str>| panic!("a row of {N} fields: {fields:?}"))
        })
        .collect()
}

/// The documents, with their names: a group for each query, A for Q1, B for Q2 and C for Q3.
///
/// Each group has the text of its query, the same meaning in other words, and the words of the
/// query in other relations, or some of them, so that the ways to query find different documents:
///
/// - A1 to A8: the same sentence, the same in another word order, the roles reversed, a relative
///   clause, the passive, every word in another event, no 犬, and 犬 alone.
/// - B1 to B6: the same phrase, the same in another word order, every word with 近い on another
///   word, 近く in place of 近い, no ホテル, and ホテル alone.
/// - C1 to C6: the same phrase, the same in another word order, a means, the negation, every
///   word in another relation, and 効く in place of 治す.
///
/// The groups are on different subjects: each word of a query is in less than half of the
/// documents, and FTS5 floors the IDF of a word that half of them or more have.
pub fn documents() -> Vec<(&'static str, &'static str)> {
    rows(DOCUMENTS)
        .into_iter()
        .map(|[name, text]| (name, text))
        .collect()
}

/// The queries, with their names, as a user would type them: without 。 at the end. The third
/// field says what each looks for, in the words of the example of lindera-tantivy.
pub fn queries() -> Vec<(&'static str, &'static str, &'static str)> {
    rows(QUERIES)
        .into_iter()
        .map(|[name, text, intent]| (name, text, intent))
        .collect()
}

/// Returns the path of the built extension on this platform.
///
/// # Panics
///
/// Panics when `LINDERA_SQLITE_LIB_DIR` is not set.
pub fn extension_path() -> PathBuf {
    let dir = var_os("LINDERA_SQLITE_LIB_DIR")
        .expect("LINDERA_SQLITE_LIB_DIR should name the directory of the built extension");
    PathBuf::from(dir).join(format!("{DLL_PREFIX}lindera_sqlite{DLL_SUFFIX}"))
}

/// Opens a database in memory with the extension loaded.
///
/// # Panics
///
/// Panics when the extension cannot be loaded, as [`extension_path`] does.
pub fn open_with_extension() -> Connection {
    let connection = Connection::open_in_memory().expect("SQLite should open a database");
    // SAFETY: The extension is the one built from this repository, and no SQL runs before it is
    // loaded.
    unsafe {
        connection
            .load_extension_enable()
            .expect("SQLite should allow loading extensions");
        connection
            .load_extension(extension_path(), Some("lindera_fts5_tokenizer_init"))
            .expect("SQLite should load the extension");
    }
    connection
        .load_extension_disable()
        .expect("SQLite should disallow loading extensions again");
    connection
}

/// `text` as a string of an FTS5 query, in double quotes.
///
/// FTS5 analyzes the string with the tokenizer of the table, as it does the text of a document,
/// and finds the documents with its words in its order, next to each other: a phrase. A token
/// that the tokenizer drops, such as a particle, leaves no gap, so 市販の薬 finds 市販薬の.
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// An FTS5 query of `texts`, each [`quoted`], joined by `operator`, ` OR ` or ` AND `.
///
/// The example `dependency_pairs` passes the bunsetsu of a query as they are written, and not
/// its words: a base form alone can be analyzed as another word. 嫌い, the base form of 嫌いだ,
/// is 嫌う when it stands alone, while 嫌いだ。 gives 嫌い. A string without a word, such as 。,
/// finds no document.
pub fn join(texts: &[String], operator: &str) -> String {
    texts
        .iter()
        .map(|text| quoted(text))
        .collect::<Vec<_>>()
        .join(operator)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_the_documents_and_the_queries() {
        let documents = documents();
        assert_eq!(documents.len(), 20);
        assert_eq!(documents[0], ("A1", "犬が人を噛んだ。"));
        assert_eq!(documents[19], ("C6", "頭痛に効く薬を探した。"));
        let queries = queries();
        assert_eq!(
            queries.iter().map(|(name, ..)| *name).collect::<Vec<_>>(),
            ["Q1", "Q2", "Q3"]
        );
        assert_eq!(
            queries[2],
            ("Q3", "頭痛を治す薬", "a medicine that cures a headache")
        );
    }

    #[test]
    #[should_panic(expected = "a row of 2 fields")]
    fn it_refuses_a_row_of_another_number_of_fields() {
        rows::<2>("name\ttext\nA1\ttext\textra\n");
    }

    #[test]
    fn it_quotes_and_joins() {
        assert_eq!(quoted("say \"hi\""), "\"say \"\"hi\"\"\"");
        let texts = ["犬が".to_string(), "人を".to_string()];
        assert_eq!(join(&texts, " OR "), "\"犬が\" OR \"人を\"");
    }
}
