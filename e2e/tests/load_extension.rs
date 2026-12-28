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

/// The configuration converts a number in kanji to Arabic numerals, and leaves its counter a token
/// of its own: 三十五本 and 35本 find each other, the phrase too, and 35 alone finds both.
#[test]
fn it_finds_a_number_in_kanji_with_the_same_number_in_arabic_numerals() {
    let connection = open_with_extension();
    connection
        .execute_batch(
            "CREATE VIRTUAL TABLE counts USING fts5(content, tokenize='lindera_tokenizer');
             INSERT INTO counts(rowid, content) VALUES
               (1, '鉛筆を三十五本買った。'),
               (2, '鉛筆を35本買った。'),
               (3, '十分な説明があった。');",
        )
        .expect("FTS5 should index the text with the tokenizer");

    let find = |query: &str| -> Vec<i64> {
        connection
            .prepare("SELECT rowid FROM counts WHERE counts MATCH ?1 ORDER BY rowid")
            .expect("MATCH should be queried")
            .query_map([query], |row| row.get(0))
            .expect("MATCH should return rows")
            .collect::<Result<_, _>>()
            .expect("the row IDs should be integers")
    };
    let wrong: Vec<(&str, Vec<i64>)> = ["35本", "三十五本", "\"35本\"", "35"]
        .into_iter()
        .map(|query| (query, find(query)))
        .filter(|(_, found)| found != &[1, 2])
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");

    // A known limit: the query 十分 is 十 and the counter 分, which become 10 and 分, while the
    // 十分 of 十分な説明 is a word that is not a number.
    assert_eq!(find("十分"), Vec::<i64>::new());
}

/// With `query any`, a document is found by any token of the query, so a symbol that is a token
/// finds every document that has the symbol.
#[test]
fn it_searches_without_case_and_without_symbols() {
    let connection = open_with_extension();
    connection
        .execute_batch(
            "CREATE VIRTUAL TABLE symbols USING fts5(content, tokenize='lindera_tokenizer query any');
             INSERT INTO symbols(rowid, content) VALUES
               (1, '東京、大阪へ行く。'),
               (2, 'りんご,みかんを買う。'),
               (3, 'Linderaを使う。'),
               (4, '割合は50%。');",
        )
        .expect("FTS5 should index the text with the tokenizer");

    let find = |query: &str| -> Vec<i64> {
        connection
            .prepare("SELECT rowid FROM symbols WHERE symbols MATCH ?1 ORDER BY rowid")
            .expect("MATCH should be queried")
            .query_map([query], |row| row.get(0))
            .expect("MATCH should return rows")
            .collect::<Result<_, _>>()
            .expect("the row IDs should be integers")
    };
    let cases: [(&str, &[i64]); 6] = [
        ("\"東京,大阪\"", &[1]),
        // IPADIC makes one token of ) and 。, and one of % and 。.
        ("\"（笑）。\"", &[]),
        ("\",\"", &[]),
        ("lindera", &[3]),
        ("LINDERA", &[3]),
        ("Lindera", &[3]),
    ];
    let wrong: Vec<(&str, Vec<i64>)> = cases
        .into_iter()
        .map(|(query, expected)| (query, expected, find(query)))
        .filter(|(_, expected, found)| found != expected)
        .map(|(query, _, found)| (query, found))
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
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
