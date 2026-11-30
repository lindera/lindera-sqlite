//! Opens SQLite with the lindera-sqlite extension, for the tests of this package (`tests/`), its
//! examples (`examples/`) and the measurement in `eval/`, and holds the documents and the queries
//! that the example `dependency_pairs` and the test `dependency_pair_indexes` search, and how FTS5
//! queries are written for them. With the feature `dependency`, [`pairs`] makes the dependency
//! pairs of a text, as the example and the measurement do.
//!
//! The extension is the one built from this repository, which `LINDERA_SQLITE_LIB_DIR` names the
//! directory of, such as `target/debug`.

use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::env::var_os;
use std::path::PathBuf;

use rusqlite::Connection;

#[cfg(feature = "dependency")]
pub mod pairs;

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

/// The documents: a group for each query, A for Q1, B for Q2 and C for Q3.
///
/// Each group has the text of its query, the same meaning in other words, and
/// the words of the query in other relations, or some of them, so that the ways
/// to query find different documents. The groups are on different subjects:
/// each word of a query is in less than half of the documents, and FTS5 floors
/// the IDF of a word that half of them or more have.
pub const DOCUMENTS: [(&str, &str); 20] = [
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

/// The queries, as a user would type them: without 。 at the end. The third
/// field says what each looks for, in the words of the example of lindera-tantivy.
pub const QUERIES: [(&str, &str, &str); 3] = [
    (
        "Q1",
        "犬が人を噛んだ",
        "a dog bites a person (the dog is the subject)",
    ),
    ("Q2", "駅に近いホテル", "a hotel that is near the station"),
    ("Q3", "頭痛を治す薬", "a medicine that cures a headache"),
];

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
