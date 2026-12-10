//! SQLite FTS5 extension integration.
//!
//! This module provides the entry point of the loadable extension, which SQLite calls when it
//! loads the extension, and the routines of SQLite that the extension calls: those of the table
//! of routines that SQLite passes to the entry point. The registration itself is in the module
//! `fts5`, which the registration in the process of an application shares.
//!
//! # Safety
//!
//! This module contains extensive unsafe code to interface with SQLite's C API.
//! All public functions follow FFI safety conventions and use panic catching to
//! prevent unwinding across the FFI boundary.

use core::ptr::null_mut;
use libc::{c_char, c_int, c_uchar, c_void};

use crate::common::*;
use crate::fts5::{self, Sqlite3, Sqlite3Stmt, SqliteRoutines};

/// SQLite extension API function table provided by SQLite.
///
/// Reuse the `libsqlite3-sys` FFI definition instead of maintaining a massive
/// hand-written struct. Its layout matches SQLite's `sqlite3_api_routines` ABI,
/// so this alias is sufficient.
pub type Sqlite3APIRoutines = libsqlite3_sys::sqlite3_api_routines;

/// The routines of SQLite in the table that SQLite passes to the entry point of the extension.
struct TableRoutines<'a> {
    raw: &'a Sqlite3APIRoutines,
}

impl TableRoutines<'_> {
    /// Reads the table `p_api`, or fails with [`SQLITE_INTERNAL`] when it is null.
    ///
    /// # Safety
    ///
    /// `p_api` is null, or the table of routines that SQLite passed to the entry point.
    unsafe fn new(p_api: *const c_void) -> Result<Self, c_int> {
        let raw =
            unsafe { (p_api as *const Sqlite3APIRoutines).as_ref() }.ok_or(SQLITE_INTERNAL)?;
        Ok(Self { raw })
    }
}

impl SqliteRoutines for TableRoutines<'_> {
    fn libversion_number(&self) -> Result<c_int, c_int> {
        let libversion_number = self.raw.libversion_number.ok_or(SQLITE_INTERNAL)?;
        Ok(unsafe { libversion_number() })
    }

    unsafe fn prepare(
        &self,
        db: *mut Sqlite3,
        sql: *const c_char,
        stmt: *mut *mut Sqlite3Stmt,
    ) -> c_int {
        match self.raw.prepare {
            Some(prepare) => unsafe { prepare(db, sql, -1, stmt, null_mut()) },
            None => SQLITE_INTERNAL,
        }
    }

    unsafe fn bind_pointer(
        &self,
        stmt: *mut Sqlite3Stmt,
        pointer: *mut c_void,
        type_name: *const c_char,
    ) -> c_int {
        match self.raw.bind_pointer {
            Some(bind_pointer) => unsafe { bind_pointer(stmt, 1, pointer, type_name, None) },
            None => SQLITE_INTERNAL,
        }
    }

    unsafe fn step(&self, stmt: *mut Sqlite3Stmt) -> c_int {
        match self.raw.step {
            Some(step) => unsafe { step(stmt) },
            None => SQLITE_INTERNAL,
        }
    }

    unsafe fn finalize(&self, stmt: *mut Sqlite3Stmt) -> c_int {
        match self.raw.finalize {
            Some(finalize) => unsafe { finalize(stmt) },
            None => SQLITE_INTERNAL,
        }
    }
}

/// Extension initialization entry point.
///
/// This is the main entry point called by SQLite when loading the extension via
/// `.load` command or `sqlite3_load_extension()`. It registers the Lindera tokenizer
/// with the FTS5 subsystem, whose tables read the configuration that `LINDERA_CONFIG_FILE`
/// names, or the one of their argument `config`.
///
/// # Parameters
///
/// - `db` - SQLite database handle
/// - `_pz_err_msg` - Pointer to error message string (unused)
/// - `p_api` - Pointer to [`Sqlite3APIRoutines`] function table
///
/// # Returns
///
/// - [`SQLITE_OK`] - Extension loaded successfully
/// - [`SQLITE_INTERNAL`] - Internal error or panic occurred
/// - [`SQLITE_MISUSE`] - SQLite version too old or API version mismatch
/// - Any other code - A routine of SQLite, or `xCreateTokenizer`, that fails
///
/// # Safety
///
/// This function is marked `unsafe(no_mangle)` and `extern "C"` for FFI compatibility.
/// It catches panics to prevent unwinding across the FFI boundary.
///
/// # C API Usage
///
/// ```c
/// // In SQLite
/// .load ./liblindera_sqlite lindera_fts5_tokenizer_init
/// ```
///
/// Or programmatically:
///
/// ```c
/// sqlite3_load_extension(db, "./liblindera_sqlite.so",
///                       "lindera_fts5_tokenizer_init", &err);
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lindera_fts5_tokenizer_init(
    db: *mut Sqlite3,
    _pz_err_msg: *mut *mut c_uchar,
    p_api: *const c_void,
) -> c_int {
    crate::common::ffi_panic_boundary(|| {
        let routines = unsafe { TableRoutines::new(p_api)? };
        // SAFETY: SQLite calls the entry point with an open connection, and the table of the
        // routines of that SQLite.
        unsafe { fts5::register(&routines, db, None) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{offset_of, size_of};

    /// Checks the positions of the routines this extension calls against `sqlite3ext.h`.
    ///
    /// SQLite only ever appends to `sqlite3_api_routines`, so these positions hold for every
    /// version. Bindings that disagree would call a different routine than the intended one.
    #[test]
    fn it_matches_the_sqlite_api_routine_positions() {
        let positions = [
            ("finalize", offset_of!(Sqlite3APIRoutines, finalize)),
            (
                "libversion_number",
                offset_of!(Sqlite3APIRoutines, libversion_number),
            ),
            ("prepare", offset_of!(Sqlite3APIRoutines, prepare)),
            ("step", offset_of!(Sqlite3APIRoutines, step)),
            ("bind_pointer", offset_of!(Sqlite3APIRoutines, bind_pointer)),
        ]
        .map(|(name, offset)| (name, offset / size_of::<*const c_void>()));

        assert_eq!(
            positions,
            [
                ("finalize", 57),
                ("libversion_number", 67),
                ("prepare", 72),
                ("step", 94),
                ("bind_pointer", 219),
            ]
        );
    }
}
