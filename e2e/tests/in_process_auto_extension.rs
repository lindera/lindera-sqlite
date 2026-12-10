//! Links lindera-sqlite into the process, and registers the tokenizer with
//! `register_auto_extension` on every connection that the process opens after it.
//!
//! The registration reaches every connection of the process, so this test binary has this one
//! test. It runs without `LINDERA_CONFIG_FILE` and `LINDERA_CONFIG_PATH`
//! (`make e2e-in-process`).

use lindera_sqlite::{load_tokenizer_from, register_auto_extension};
use lindera_sqlite_e2e::in_process::{
    ALL_TOKENS, CONFIGURED_TOKENS, assert_no_configuration_variables, assert_no_tokenizer,
    create_table, found, ipadic_config, ipadic_tokenizer, terms,
};
use rusqlite::Connection;

fn open() -> Connection {
    Connection::open_in_memory().expect("SQLite should open a database")
}

#[test]
fn it_registers_the_tokenizer_on_the_connections_opened_after_it() {
    assert_no_configuration_variables();
    let before = open();

    register_auto_extension(ipadic_tokenizer()).expect("the tokenizer should register");
    let after = open();
    create_table(&after, "docs", "");
    assert_eq!(terms(&after, "docs", 1), ALL_TOKENS);
    assert_eq!(found(&after, "docs", "本"), [1]);

    // SQLite calls the auto extensions when it opens a connection, not on the open ones.
    assert_no_tokenizer(&before);

    // A second registration takes the place of the tokenizer for the connections opened after
    // it, and a connection opened before it keeps the tokenizer it got.
    let configured = load_tokenizer_from(&ipadic_config()).expect("the configuration of IPADIC");
    register_auto_extension(configured).expect("the second tokenizer should register");
    let replaced = open();
    create_table(&replaced, "docs", "");
    assert_eq!(terms(&replaced, "docs", 1), CONFIGURED_TOKENS);

    create_table(&after, "later", "");
    assert_eq!(terms(&after, "later", 1), ALL_TOKENS);
}
