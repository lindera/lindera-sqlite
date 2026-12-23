//! Opens SQLite with the lindera-sqlite extension, for the end-to-end tests of this package
//! (`tests/`).
//!
//! The extension is the one built from this repository, which `LINDERA_SQLITE_LIB_DIR` names the
//! directory of, such as `target/debug`. The tests that link lindera-sqlite into the process
//! instead, with the feature `in-process`, use the module `in_process`.

use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::env::var_os;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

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

/// Opens a database in memory with the extension loaded, and makes the root of the repository the
/// working directory, which Cargo sets to the directory of this package: the configurations that
/// `make dictionary` writes name the dictionary and the model by paths relative to the root, and the
/// variables of the tests name the configurations so.
///
/// # Panics
///
/// Panics when the extension cannot be loaded, as [`extension_path`] does.
pub fn open_with_extension() -> Connection {
    std::env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."))
        .expect("the root of the repository should be a directory");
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

/// Helpers of the tests that link lindera-sqlite into the process and register its tokenizer on
/// the bundled SQLite of rusqlite (`in_process` and `in_process_auto_extension`).
#[cfg(feature = "in-process")]
pub mod in_process {
    use std::env::var_os;
    use std::path::{Path, PathBuf};

    use lindera::analysis::tokenizer::Tokenizer;
    use lindera::dictionary::load_dictionary;
    use lindera::mode::Mode;
    use lindera::segmenter::Segmenter;
    use rusqlite::Connection;

    /// The tokens of 彼は本を読んだ with [`ipadic_tokenizer`], which keeps the particles は and を
    /// and the auxiliary verb だ.
    pub const ALL_TOKENS: [&str; 6] = ["彼", "は", "本", "を", "読ん", "だ"];

    /// The tokens of 彼は本を読んだ with the configuration [`ipadic_config`], which removes the
    /// particles and the auxiliary verb.
    pub const CONFIGURED_TOKENS: [&str; 3] = ["彼", "本", "読ん"];

    /// Panics when the process has `LINDERA_CONFIG_FILE` or `LINDERA_CONFIG_PATH`, so that the
    /// tokenizer of a table without the argument `config` can only be the one that a test
    /// registers: with either of them, a tokenizer that ignored the registered one would read the
    /// configuration of the variable instead, and could pass.
    pub fn assert_no_configuration_variables() {
        for name in ["LINDERA_CONFIG_FILE", "LINDERA_CONFIG_PATH"] {
            assert!(
                var_os(name).is_none(),
                "run the test without {name}, as `make e2e` does"
            );
        }
    }

    /// Makes a tokenizer in code, with no configuration file: the embedded IPADIC, and no filter.
    pub fn ipadic_tokenizer() -> Tokenizer {
        let dictionary = load_dictionary("embedded://ipadic").expect("IPADIC should be embedded");
        Tokenizer::new(Segmenter::new(Mode::Normal, dictionary, None))
    }

    /// Opens a database in memory, and registers the tokenizer of [`ipadic_tokenizer`] on it with
    /// `register_tokenizer`.
    ///
    /// # Panics
    ///
    /// Panics when SQLite cannot open the database or the tokenizer does not register.
    pub fn open_with_tokenizer() -> Connection {
        let connection = Connection::open_in_memory().expect("SQLite should open a database");
        // SAFETY: The handle is the one of the open connection, of the SQLite of rusqlite, which
        // lindera-sqlite links too.
        unsafe {
            lindera_sqlite::register_tokenizer(connection.handle().cast(), ipadic_tokenizer())
        }
        .expect("the tokenizer should register");
        connection
    }

    /// Returns the path of the configuration `resources/lindera.yml`, which removes particles and
    /// auxiliary verbs from the tokens of IPADIC.
    pub fn ipadic_config() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("resources")
            .join("lindera.yml")
    }

    /// Creates the table `table` of `lindera_tokenizer`, with the arguments `arguments` of
    /// `tokenize` after the name of the tokenizer, and adds 彼は本を読んだ as its row 1.
    ///
    /// # Panics
    ///
    /// Panics when SQLite cannot create the table or add the row.
    pub fn create_table(connection: &Connection, table: &str, arguments: &str) {
        connection
            .execute_batch(&format!(
                "CREATE VIRTUAL TABLE {table} USING fts5(body, \
                 tokenize = \"lindera_tokenizer {arguments}\");
                 INSERT INTO {table} (rowid, body) VALUES (1, '彼は本を読んだ');"
            ))
            .unwrap_or_else(|error| panic!("the table {table} should be created: {error}"));
    }

    /// Returns the terms of the row `rowid` of the table `table`, in the order of the text.
    pub fn terms(connection: &Connection, table: &str, rowid: i64) -> Vec<String> {
        connection
            .execute_batch(&format!(
                "CREATE VIRTUAL TABLE IF NOT EXISTS {table}_terms \
                 USING fts5vocab({table}, 'instance')"
            ))
            .expect("fts5vocab should be created");
        connection
            .prepare(&format!(
                "SELECT term FROM {table}_terms WHERE doc = ?1 ORDER BY offset"
            ))
            .expect("fts5vocab should be queried")
            .query_map([rowid], |row| row.get(0))
            .expect("fts5vocab should return rows")
            .collect::<Result<_, _>>()
            .expect("the terms should be text")
    }

    /// Returns the row IDs that the query `query` finds in the table `table`, in ascending order.
    pub fn found(connection: &Connection, table: &str, query: &str) -> Vec<i64> {
        connection
            .prepare(&format!(
                "SELECT rowid FROM {table} WHERE {table} MATCH ?1 ORDER BY rowid"
            ))
            .expect("MATCH should be queried")
            .query_map([query], |row| row.get(0))
            .expect("MATCH should return rows")
            .collect::<Result<_, _>>()
            .expect("the row IDs should be integers")
    }

    /// Panics unless a table of `lindera_tokenizer` fails with `no such tokenizer` on
    /// `connection`: on a connection that the tokenizer is not registered on.
    pub fn assert_no_tokenizer(connection: &Connection) {
        let error = connection
            .execute_batch(
                "CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = 'lindera_tokenizer')",
            )
            .expect_err("the table should not be created without the tokenizer");
        assert!(
            error
                .to_string()
                .contains("no such tokenizer: lindera_tokenizer"),
            "{error}"
        );
    }
}
