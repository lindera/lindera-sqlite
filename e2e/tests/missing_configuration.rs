//! A table of `lindera_tokenizer` in a process with neither `LINDERA_CONFIG_FILE` nor
//! `LINDERA_CONFIG_PATH`: without the argument `config` of `tokenize`, the table cannot be created,
//! and the error is `SQLITE_ERROR`; with it, the table indexes and finds its rows.
//!
//! The configuration is the one that `LINDERA_CONFIG_FILE` names when the test starts. The test then
//! removes the variables from its process. Each file of `tests/` is a test binary run in a process
//! of its own, and this one has no other test, so the other tests keep the variables.

use lindera_sqlite_e2e::open_with_extension;
use rusqlite::Error;

/// The result code `SQLITE_ERROR`, which the extended code of the error has to be.
const SQLITE_ERROR: i32 = 1;

#[test]
fn it_needs_a_configuration_without_the_variables() {
    let config = std::env::var("LINDERA_CONFIG_FILE")
        .expect("LINDERA_CONFIG_FILE should name the configuration");
    // SAFETY: This is the only test of this binary, and no other thread of it reads the
    // environment: the extension reads the variables when a table is created, after this.
    unsafe {
        std::env::remove_var("LINDERA_CONFIG_FILE");
        std::env::remove_var("LINDERA_CONFIG_PATH");
    }
    let connection = open_with_extension();

    let error = connection
        .execute_batch(
            "CREATE VIRTUAL TABLE plain USING fts5(text, tokenize = 'lindera_tokenizer')",
        )
        .expect_err("a table without a configuration should not be created");
    match &error {
        Error::SqliteFailure(failure, message) => {
            assert_eq!(failure.extended_code.get(), SQLITE_ERROR, "{error}");
            assert!(
                message
                    .as_deref()
                    .is_some_and(|message| message.contains("error in tokenizer constructor")),
                "{error}"
            );
        }
        other => panic!("the error should be one of SQLite, not {other}"),
    }

    connection
        .execute_batch(&format!(
            "CREATE VIRTUAL TABLE configured USING fts5(text, \
             tokenize = \"lindera_tokenizer config '{config}'\")"
        ))
        .expect("a table with config should be created");
    connection
        .execute(
            "INSERT INTO configured (text) VALUES ('形態素解析エンジン')",
            [],
        )
        .expect("a row should be added");
    let found: i64 = connection
        .query_row(
            "SELECT count(*) FROM configured WHERE configured MATCH '解析'",
            [],
            |row| row.get(0),
        )
        .expect("the query should run");
    assert_eq!(found, 1);
}
