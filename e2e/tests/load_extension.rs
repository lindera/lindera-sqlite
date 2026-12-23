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
            "Lindera",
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
