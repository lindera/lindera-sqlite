//! Opens SQLite with the lindera-sqlite extension, for the tests of this package
//! (`tests/load_extension.rs`) and its examples (`examples/`).
//!
//! The extension is the one built from this repository, which `LINDERA_SQLITE_LIB_DIR` names the
//! directory of, such as `target/debug`.

use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::env::var_os;
use std::path::PathBuf;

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
