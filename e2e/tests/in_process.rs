//! Links lindera-sqlite into the process, as an application with the bundled SQLite of rusqlite
//! does, registers the tokenizer on a connection with `register_tokenizer`, and uses it through
//! FTS5, with no built extension and no configuration file.
//!
//! The tests run without `LINDERA_CONFIG_FILE` and `LINDERA_CONFIG_PATH` (`make e2e-in-process`),
//! so that the tokenizer of a table comes from the code, or from the argument `config` of
//! `tokenize`.

use lindera_sqlite::{SQLITE_MISUSE, register_tokenizer};
use lindera_sqlite_e2e::in_process::{
    ALL_TOKENS, CONFIGURED_TOKENS, assert_no_configuration_variables, assert_no_tokenizer,
    create_table, found, ipadic_config, ipadic_tokenizer, open_with_tokenizer, terms,
};
use rusqlite::Connection;

#[test]
fn it_has_no_tokenizer_before_the_registration() {
    let connection = Connection::open_in_memory().expect("SQLite should open a database");
    assert_no_tokenizer(&connection);
}

#[test]
fn it_indexes_and_finds_japanese_text_with_the_tokenizer_of_the_code() {
    assert_no_configuration_variables();
    let connection = open_with_tokenizer();
    create_table(&connection, "docs", "");

    assert_eq!(terms(&connection, "docs", 1), ALL_TOKENS);
    assert_eq!(found(&connection, "docs", "本"), [1]);
    assert_eq!(found(&connection, "docs", "辞書"), [] as [i64; 0]);
}

#[test]
fn it_puts_the_tokens_of_a_query_at_one_position_with_query_any() {
    assert_no_configuration_variables();
    let connection = open_with_tokenizer();
    connection
        .execute_batch(
            "CREATE VIRTUAL TABLE phrase USING fts5(body, tokenize = 'lindera_tokenizer');
             CREATE VIRTUAL TABLE any_token USING fts5(body,
                 tokenize = 'lindera_tokenizer query any');
             INSERT INTO phrase (rowid, body) VALUES (1, '形態素の解析'), (2, '解析エンジン');
             INSERT INTO any_token (rowid, body) SELECT rowid, body FROM phrase;",
        )
        .expect("the tables should be created");

    // 形態素解析 is the phrase of 形態素 and 解析, which no row has, and with query any it finds
    // the rows with either of them.
    assert_eq!(found(&connection, "phrase", "形態素解析"), [] as [i64; 0]);
    assert_eq!(found(&connection, "any_token", "形態素解析"), [1, 2]);
}

#[test]
fn it_reads_the_configuration_that_config_names_in_place_of_the_registered_tokenizer() {
    assert_no_configuration_variables();
    let connection = open_with_tokenizer();
    create_table(&connection, "registered", "");
    create_table(
        &connection,
        "configured",
        &format!("config '{}'", ipadic_config().display()),
    );

    assert_eq!(terms(&connection, "registered", 1), ALL_TOKENS);
    assert_eq!(terms(&connection, "configured", 1), CONFIGURED_TOKENS);
}

#[test]
fn it_refuses_a_null_connection() {
    // SAFETY: A null connection is what the function checks for.
    let result = unsafe { register_tokenizer(std::ptr::null_mut(), ipadic_tokenizer()) };
    assert_eq!(result, Err(SQLITE_MISUSE));
}
