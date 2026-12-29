//! Loads the built extension into SQLite and uses it through FTS5.
//!
//! The tests need three environment variables, whose paths can be relative to the root of the
//! repository:
//!
//! - `LINDERA_SQLITE_LIB_DIR`: the directory of the built extension, such as `target/debug`
//! - `LINDERA_CONFIG_FILE`: the Lindera configuration, that of `resources/lindera.yml`
//! - `LINDERA_DEPENDENCY_PAIRS_CONFIG_FILE`: the configuration of the dependency pairs, that of
//!   `resources/lindera-dependency-pairs.yml`
//!
//! `make test_debug` gives them those that `make dictionary` writes, which name IPADIC and the model
//! of the dependency filter in files, so that the extension needs neither inside it.

use lindera_sqlite_e2e::open_with_extension;
use lindera_sqlite_examples::rows;
use rusqlite::Connection;

#[test]
fn it_indexes_and_finds_japanese_text() {
    let connection = open_with_extension();
    connection
        .execute_batch(
            "CREATE VIRTUAL TABLE example USING fts5(content, tokenize='lindera_tokenizer');
             CREATE VIRTUAL TABLE terms USING fts5vocab(example, 'instance');
             INSERT INTO example(rowid, content) VALUES
               (1, 'Ｌｉｎｄｅｒａは形態素解析ｴﾝｼﾞﾝです。ユーザー辞書も利用可能です。'),
               (2, '東京都に住んでいます。');",
        )
        .expect("FTS5 should index the text with the tokenizer");

    let terms: Vec<String> = connection
        .prepare("SELECT term FROM terms WHERE doc = 1 ORDER BY offset")
        .expect("fts5vocab should be queried")
        .query_map([], |row| row.get(0))
        .expect("fts5vocab should return rows")
        .collect::<Result<_, _>>()
        .expect("the terms should be text");
    assert_eq!(
        terms,
        [
            "lindera",
            "形態素",
            "解析",
            "エンジン",
            "ユーザ",
            "辞書",
            "利用",
            "可能"
        ]
    );

    let found: Vec<i64> = connection
        .prepare("SELECT rowid FROM example WHERE example MATCH '形態素解析'")
        .expect("MATCH should be queried")
        .query_map([], |row| row.get(0))
        .expect("MATCH should return rows")
        .collect::<Result<_, _>>()
        .expect("the row IDs should be integers");
    assert_eq!(found, [1]);
}

/// `highlight()` puts its marks at the range of bytes that the tokenizer gives for a token, in the
/// text before the character filters. １２３ comes after リンデラ, which the last of the three
/// character filters replaces with the shorter Lindera: with Lindera 7.4.3, its marks were inside
/// the character う, so that the result was not UTF-8.
#[test]
fn it_marks_the_matches_in_a_text_that_the_character_filters_shorten() {
    let connection = open_with_extension();
    connection
        .execute_batch(
            "CREATE VIRTUAL TABLE marks USING fts5(content, tokenize='lindera_tokenizer');
             INSERT INTO marks(content) VALUES ('リンデラを使う１２３');",
        )
        .expect("FTS5 should index the text with the tokenizer");

    let marked = ["lindera", "123"].map(|query| {
        let marked: Vec<u8> = connection
            .query_row(
                "SELECT CAST(highlight(marks, 0, '[', ']') AS BLOB) FROM marks WHERE marks MATCH ?1",
                [query],
                |row| row.get(0),
            )
            .expect("MATCH should find the text");
        String::from_utf8_lossy(&marked).into_owned()
    });
    assert_eq!(marked, ["[リンデラ]を使う１２３", "リンデラを使う[１２３]"]);
}

/// Creates the table `shared` of `lindera_tokenizer`, with the arguments `arguments` of `tokenize`
/// after the name of the tokenizer, and adds the documents of `resources/shared/documents.tsv`,
/// which lindera-duckdb and lindera-tantivy search too, with their numbers as the row IDs.
fn index_the_shared_documents(connection: &Connection, arguments: &str) {
    connection
        .execute_batch(&format!(
            "CREATE VIRTUAL TABLE shared USING fts5(content, tokenize='lindera_tokenizer {arguments}')"
        ))
        .expect("FTS5 should create the table with the tokenizer");
    for [id, text] in rows(include_str!("../../resources/shared/documents.tsv")) {
        let id: i64 = id.parse().expect("the number of a document");
        connection
            .execute(
                "INSERT INTO shared(rowid, content) VALUES (?1, ?2)",
                (id, text),
            )
            .expect("FTS5 should index the document");
    }
}

/// Returns the numbers of the documents of the table `shared` that have all of the words of
/// `query`, which spaces separate: each word is an FTS5 string, and FTS5 takes strings side by side
/// as an AND.
fn find_the_shared_documents(connection: &Connection, query: &str) -> Vec<i64> {
    let strings: Vec<String> = query
        .split_whitespace()
        .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
        .collect();
    connection
        .prepare("SELECT rowid FROM shared WHERE shared MATCH ?1 ORDER BY rowid")
        .expect("MATCH should be queried")
        .query_map([strings.join(" ")], |row| row.get(0))
        .expect("MATCH should return rows")
        .collect::<Result<_, _>>()
        .expect("the row IDs should be integers")
}

/// The queries of `resources/shared/queries.tsv` find the documents of the file, those that have all
/// of their words, as in lindera-duckdb and lindera-tantivy.
#[test]
fn it_finds_the_documents_of_the_shared_queries() {
    let connection = open_with_extension();
    index_the_shared_documents(&connection, "");

    let queries = rows(include_str!("../../resources/shared/queries.tsv"));
    assert!(!queries.is_empty(), "queries.tsv should have queries");
    // Collects every query that fails, so that the message shows all of them.
    let wrong: Vec<(&str, Vec<i64>, &str)> = queries
        .into_iter()
        .filter_map(|[query, documents, note]| {
            let expected: Vec<i64> = documents
                .split_whitespace()
                .map(|id| id.parse().expect("the number of a document"))
                .collect();
            let found = find_the_shared_documents(&connection, query);
            (found != expected).then_some((query, found, note))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// With `query any`, a document is found by any token of the query, so a symbol that is a token
/// finds every document that has the symbol. The shared queries do not show this: as an FTS5 string,
/// 東京,大阪 and （笑）。 find the same documents with the symbols and without them.
#[test]
fn it_finds_no_document_by_a_symbol_alone_with_query_any() {
    let connection = open_with_extension();
    index_the_shared_documents(&connection, "query any");

    // Not document 8, りんご,みかんを買う。, which has the comma.
    assert_eq!(
        find_the_shared_documents(&connection, "東京,大阪"),
        [2, 3, 4]
    );
    // Not document 10, 割合は50%。: IPADIC makes one token of ) and 。, and one of % and 。.
    assert_eq!(find_the_shared_documents(&connection, "（笑）。"), [9]);
}

/// The configuration of `examples/cli` is `resources/lindera.yml` but for the dictionary, which it
/// reads from a directory, and for the comments.
#[test]
fn it_has_the_shared_filters_in_the_example_of_the_command_line() {
    let settings = |config: &'static str| -> Vec<&'static str> {
        config
            .lines()
            .filter(|line| {
                let line = line.trim_start();
                !line.is_empty() && !line.starts_with('#') && !line.starts_with("dictionary:")
            })
            .collect()
    };
    let example = settings(include_str!("../../examples/cli/lindera.yml"));
    assert_eq!(
        example,
        settings(include_str!("../../resources/lindera.yml"))
    );
}

/// The dependency filter is in every build, through the default feature `dependency`, and reads its
/// model from the file that the configuration names.
#[test]
fn it_indexes_dependency_pairs() {
    let config = std::env::var("LINDERA_DEPENDENCY_PAIRS_CONFIG_FILE")
        .expect("LINDERA_DEPENDENCY_PAIRS_CONFIG_FILE should name the configuration of the pairs");
    let connection = open_with_extension();
    connection
        .execute_batch(&format!(
            "CREATE VIRTUAL TABLE pairs USING fts5(content,
               tokenize = \"lindera_tokenizer config '{config}'\");
             CREATE VIRTUAL TABLE pair_terms USING fts5vocab(pairs, 'instance');
             INSERT INTO pairs(rowid, content) VALUES (1, '頭痛を治す薬');"
        ))
        .expect("FTS5 should index the pairs of the text");

    let terms: Vec<String> = connection
        .prepare("SELECT term FROM pair_terms ORDER BY offset")
        .expect("fts5vocab should be queried")
        .query_map([], |row| row.get(0))
        .expect("fts5vocab should return rows")
        .collect::<Result<_, _>>()
        .expect("the terms should be text");
    assert_eq!(terms, ["頭痛>治す", "治す>薬"]);
}
