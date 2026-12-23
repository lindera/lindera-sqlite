//! The registration of the Lindera tokenizer in SQLite WASM, the official build of SQLite for
//! WebAssembly.
//!
//! SQLite WASM has no `sqlite3_load_extension`. `wasm/lindera_sqlite.js` does its work: it puts
//! this crate, linked into a WebAssembly module of its own, on the memory and the function table of
//! SQLite WASM, and calls [`lindera_sqlite_wasm_init`]. The module calls the functions of SQLite
//! directly, as an application that links SQLite does, since a build without the loading of
//! extensions passes no table of routines to an entry point.

use libc::c_int;

use crate::in_process::register_default_auto_extension;

/// Registers `lindera_tokenizer` with FTS5 on every connection opened after this call. Its tables
/// take the configuration that `LINDERA_CONFIG_FILE` names, or the one of their argument `config`,
/// as with the loadable extension.
///
/// # Returns
///
/// The result code of `sqlite3_auto_extension`.
#[unsafe(no_mangle)]
pub extern "C" fn lindera_sqlite_wasm_init() -> c_int {
    register_default_auto_extension()
}
