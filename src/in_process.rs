//! The registration of the Lindera tokenizer in the process of an application that links SQLite,
//! such as one with the bundled SQLite of rusqlite, without the feature `extension`.
//!
//! The registration calls the SQLite linked into the application directly, through the functions
//! of libsqlite3-sys without its feature `loadable_extension`.

use core::ptr::null_mut;
use std::sync::{Mutex, PoisonError};

use libc::{c_char, c_int, c_void};

use lindera::analysis::tokenizer::Tokenizer;

use crate::common::*;
use crate::fts5::{self, Sqlite3, Sqlite3Stmt, SqliteRoutines};

/// The routines of the SQLite linked into the application.
struct LinkedRoutines;

impl SqliteRoutines for LinkedRoutines {
    fn libversion_number(&self) -> Result<c_int, c_int> {
        Ok(unsafe { libsqlite3_sys::sqlite3_libversion_number() })
    }

    unsafe fn prepare(
        &self,
        db: *mut Sqlite3,
        sql: *const c_char,
        stmt: *mut *mut Sqlite3Stmt,
    ) -> c_int {
        unsafe { libsqlite3_sys::sqlite3_prepare_v2(db, sql, -1, stmt, null_mut()) }
    }

    unsafe fn bind_pointer(
        &self,
        stmt: *mut Sqlite3Stmt,
        pointer: *mut c_void,
        type_name: *const c_char,
    ) -> c_int {
        unsafe { libsqlite3_sys::sqlite3_bind_pointer(stmt, 1, pointer, type_name, None) }
    }

    unsafe fn step(&self, stmt: *mut Sqlite3Stmt) -> c_int {
        unsafe { libsqlite3_sys::sqlite3_step(stmt) }
    }

    unsafe fn finalize(&self, stmt: *mut Sqlite3Stmt) -> c_int {
        unsafe { libsqlite3_sys::sqlite3_finalize(stmt) }
    }
}

/// Registers `lindera_tokenizer` with FTS5 on the connection `db`, so that its tables with
/// `tokenize='lindera_tokenizer'` take clones of `tokenizer`, with no configuration file.
///
/// The argument `config <path>` of `tokenize` gives a table the configuration of the file in
/// place of `tokenizer`, and `query any` works as with the loadable extension.
///
/// With rusqlite, `db` is the handle of the connection, and `tokenizer` can be one on an embedded
/// dictionary:
///
/// ```ignore
/// use lindera::analysis::tokenizer::Tokenizer;
/// use lindera::dictionary::load_dictionary;
/// use lindera::mode::Mode;
/// use lindera::segmenter::Segmenter;
///
/// let dictionary = load_dictionary("embedded://ipadic")?;
/// let tokenizer = Tokenizer::new(Segmenter::new(Mode::Normal, dictionary, None));
///
/// let connection = rusqlite::Connection::open_in_memory()?;
/// // SAFETY: The handle is the one of an open connection.
/// unsafe { lindera_sqlite::register_tokenizer(connection.handle().cast(), tokenizer) }
///     .expect("the tokenizer should register");
/// connection.execute_batch(
///     "CREATE VIRTUAL TABLE docs USING fts5(body, tokenize='lindera_tokenizer');",
/// )?;
/// ```
///
/// # Errors
///
/// - [`SQLITE_MISUSE`] - A null `db`, an SQLite older than 3.20.0, or an FTS5 older than its API
///   version 2
/// - Any other code - A routine of SQLite, or `xCreateTokenizer`, that fails, such as the
///   preparation of `SELECT fts5(?1)` on an SQLite without FTS5
///
/// # Safety
///
/// `db` is null or an open connection (`sqlite3*`) of the SQLite linked into the application.
pub unsafe fn register_tokenizer(db: *mut c_void, tokenizer: Tokenizer) -> Result<(), c_int> {
    if db.is_null() {
        return Err(SQLITE_MISUSE);
    }
    unsafe { fts5::register(&LinkedRoutines, db.cast::<Sqlite3>(), Some(tokenizer)) }
}

/// The tokenizer that [`register_auto_extension`] registers on the connections opened after it.
static AUTO_EXTENSION_TOKENIZER: Mutex<Option<Tokenizer>> = Mutex::new(None);

// The tokenizers go to the connections, which an application may use from any thread, and the
// one of `register_auto_extension` stays in a static that every thread reads.
const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Tokenizer>();
};

/// Registers `lindera_tokenizer` with FTS5 on every connection that the application opens after
/// this call, with `sqlite3_auto_extension`, as [`register_tokenizer`] does on one connection.
///
/// The connections take clones of `tokenizer`. A second call takes the place of the tokenizer
/// for the connections opened after it. The connections opened before the first call do not have
/// the tokenizer, and [`register_tokenizer`] registers it on one of them.
///
/// ```ignore
/// lindera_sqlite::register_auto_extension(tokenizer).expect("the tokenizer should register");
///
/// let connection = rusqlite::Connection::open_in_memory()?;
/// connection.execute_batch(
///     "CREATE VIRTUAL TABLE docs USING fts5(body, tokenize='lindera_tokenizer');",
/// )?;
/// ```
///
/// # Errors
///
/// The result code of `sqlite3_auto_extension` when it fails, such as `SQLITE_NOMEM`. The
/// registration on each connection happens later, when SQLite opens it, and when it fails, as on
/// an SQLite without FTS5, SQLite fails the opening of the connection, as it does for any
/// automatic extension that fails.
pub fn register_auto_extension(tokenizer: Tokenizer) -> Result<(), c_int> {
    *AUTO_EXTENSION_TOKENIZER
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(tokenizer);
    let rc = register_default_auto_extension();
    if rc == SQLITE_OK { Ok(()) } else { Err(rc) }
}

/// Registers `lindera_tokenizer` as [`register_auto_extension`] does, with the tokenizer that it was
/// given last, or with none, so that the tables take the configuration that `LINDERA_CONFIG_FILE`
/// names. Returns the result code of `sqlite3_auto_extension`.
pub(crate) fn register_default_auto_extension() -> c_int {
    // SQLite keeps an entry point once, however many times it is given.
    unsafe { libsqlite3_sys::sqlite3_auto_extension(Some(auto_extension_entry_point)) }
}

/// The entry point that SQLite calls on each connection it opens after
/// [`register_auto_extension`].
unsafe extern "C" fn auto_extension_entry_point(
    db: *mut Sqlite3,
    _pz_err_msg: *mut *mut c_char,
    _p_api: *const libsqlite3_sys::sqlite3_api_routines,
) -> c_int {
    ffi_panic_boundary(|| {
        let tokenizer = AUTO_EXTENSION_TOKENIZER
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        // SAFETY: SQLite calls the entry point with the connection it opens.
        unsafe { fts5::register(&LinkedRoutines, db, tokenizer) }
    })
}
