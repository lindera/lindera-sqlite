//! The registration of the Lindera tokenizer with FTS5, which the loadable extension (the module
//! `extension`) and the registration in the process of an application (the module `in_process`)
//! share.
//!
//! The registration gets the `fts5_api` of a connection with `SELECT fts5(?1)` and
//! `sqlite3_bind_pointer`, and calls its `xCreateTokenizer`. The two modes differ only in how they
//! reach the routines of SQLite: through the table of routines that SQLite passes to a loadable
//! extension, or through the functions of the SQLite linked into the application.
//! [`SqliteRoutines`] stands for either.
//!
//! # Architecture
//!
//! 1. **Registration** ([`register`]): Gets the `fts5_api` and registers `lindera_tokenizer`
//! 2. **Tokenizer Creation** ([`fts5_create_lindera_tokenizer`]): Creates the tokenizer of a table
//! 3. **Tokenization** (in `lib.rs`): Processes text and produces tokens
//! 4. **Cleanup** ([`fts5_delete_lindera_tokenizer`], [`fts5_destroy_icu_module`]): Resource deallocation
//!
//! FTS5 reaches the functions of the tokenizer through the pointers that the registration gives
//! it, not through their names. The loadable extension exports their names as it always has, and
//! an application that links the crate gets none of them.

use core::ffi::CStr;
use core::ptr::null_mut;
use libc::{c_char, c_int, c_uchar, c_void};

use lindera::analysis::tokenizer::Tokenizer;

use crate::common::*;
use crate::{lindera_fts5_tokenize, tokenizer_from_arguments_with};

/// Minimum FTS5 API version this crate requires.
///
/// Version 2 is all this crate needs — it registers a tokenizer through `xCreateTokenizer`.
/// Newer APIs are accepted at runtime, since the structure only ever grows (see
/// `ensure_fts5_api_version`).
pub const FTS5_API_VERSION: c_int = 2;

/// The version number of the oldest SQLite the tokenizer registers with, 3.20.0, as
/// `sqlite3_libversion_number()` gives it (`X * 1000000 + Y * 1000 + Z`).
///
/// The registration takes the `fts5_api` with `sqlite3_bind_pointer`, which SQLite 3.20.0 added.
/// The table of routines that an older SQLite passes to a loadable extension ends before that slot.
pub const MIN_SQLITE_VERSION_NUMBER: c_int = 3_020_000;

/// Opaque SQLite database handle.
///
/// Use the type provided by libsqlite3-sys for ABI compatibility.
pub type Sqlite3 = libsqlite3_sys::sqlite3;

/// Opaque SQLite prepared statement handle.
///
/// Use the type provided by libsqlite3-sys for ABI compatibility.
pub type Sqlite3Stmt = libsqlite3_sys::sqlite3_stmt;

/// FTS5 tokenizer API structure.
///
/// Defines the function pointers that implement a custom FTS5 tokenizer.
/// This matches the structure defined in SQLite's `fts5.h` header file.
///
/// # Fields
///
/// - `x_create` - Creates a new tokenizer instance
/// - `x_delete` - Deletes a tokenizer instance
/// - `x_tokenize` - Tokenizes input text
// fts5.h
#[repr(C)]
struct Fts5TokenizerApi {
    x_create: extern "C" fn(
        p_context: *mut c_void,
        az_arg: *const *const c_uchar,
        n_arg: c_int,
        fts5_tokenizer: *mut *mut Fts5Tokenizer,
    ) -> c_int,
    x_delete: extern "C" fn(fts5_tokenizer: *mut Fts5Tokenizer),
    x_tokenize: extern "C" fn(
        tokenizer: *mut Fts5Tokenizer,
        p_ctx: *mut c_void,
        flags: c_int,
        p_text: *const c_char,
        n_text: c_int,
        x_token: TokenFunction,
    ) -> c_int,
}

/// FTS5 API structure.
///
/// Provides access to FTS5 functionality, primarily for registering custom tokenizers.
/// This structure is obtained from SQLite at runtime via a special query.
///
/// # Fields
///
/// - `i_version` - API version number (2 or greater; SQLite 3.47.0 and later report 3)
/// - `x_create_tokenizer` - Function to register a new tokenizer with FTS5
#[repr(C)]
struct FTS5API {
    // Only the leading members are declared here — the real struct grows with each SQLite
    // release, and new members are always appended, so this prefix stays ABI-compatible.
    i_version: c_int,

    /* Create a new tokenizer */
    x_create_tokenizer: extern "C" fn(
        fts5_api: *const FTS5API,
        z_name: *const c_uchar,
        p_context: *mut c_void,
        fts5_tokenizer: *mut Fts5TokenizerApi,
        x_destroy: extern "C" fn(module: *mut c_void),
    ) -> c_int,
}

/// The routines of SQLite that the registration calls, reached as the build reaches SQLite:
/// through the table of routines of a loadable extension, or through the linked SQLite.
///
/// Each method returns the result code of the routine, and [`SQLITE_INTERNAL`] for a routine that
/// the table of routines lacks.
pub trait SqliteRoutines {
    /// `sqlite3_libversion_number()`.
    fn libversion_number(&self) -> Result<c_int, c_int>;

    /// Prepares the statement `sql` on `db` into `stmt`.
    ///
    /// # Safety
    ///
    /// `db` is an open connection, `sql` a C string, and `stmt` writable.
    unsafe fn prepare(
        &self,
        db: *mut Sqlite3,
        sql: *const c_char,
        stmt: *mut *mut Sqlite3Stmt,
    ) -> c_int;

    /// `sqlite3_bind_pointer()` of `pointer` to the first parameter of `stmt`, with the type
    /// `type_name` and no destructor.
    ///
    /// # Safety
    ///
    /// `stmt` is a prepared statement, and `type_name` a C string that outlives it.
    unsafe fn bind_pointer(
        &self,
        stmt: *mut Sqlite3Stmt,
        pointer: *mut c_void,
        type_name: *const c_char,
    ) -> c_int;

    /// `sqlite3_step()`.
    ///
    /// # Safety
    ///
    /// `stmt` is a prepared statement.
    unsafe fn step(&self, stmt: *mut Sqlite3Stmt) -> c_int;

    /// `sqlite3_finalize()`.
    ///
    /// # Safety
    ///
    /// `stmt` is a prepared statement, which is not used after this call.
    unsafe fn finalize(&self, stmt: *mut Sqlite3Stmt) -> c_int;
}

/// A prepared statement, which it finalizes when it drops, unless [`PreparedStatement::finalize`]
/// did.
struct PreparedStatement<'r, R: SqliteRoutines> {
    routines: &'r R,
    /// Null once [`PreparedStatement::finalize`] has finalized it.
    stmt: *mut Sqlite3Stmt,
}

impl<'r, R: SqliteRoutines> PreparedStatement<'r, R> {
    /// Prepares `sql` on `db`.
    ///
    /// # Safety
    ///
    /// `db` is an open connection of the SQLite that `routines` calls.
    unsafe fn new(routines: &'r R, db: *mut Sqlite3, sql: &CStr) -> Result<Self, c_int> {
        let mut stmt = null_mut::<Sqlite3Stmt>();
        let rc = unsafe { routines.prepare(db, sql.as_ptr(), &mut stmt) };
        if rc != SQLITE_OK {
            return Err(rc);
        }
        Ok(Self { routines, stmt })
    }

    fn bind_fts5_pointer(&mut self, target: &mut *mut FTS5API) -> Result<(), c_int> {
        // Bind the ADDRESS of the out-variable, matching SQLite's documented pattern:
        //
        //     fts5_api *pRet = 0;
        //     sqlite3_bind_pointer(pStmt, 1, (void*)&pRet, "fts5_api_ptr", NULL);
        //
        // `target.cast()` would auto-deref the `&mut *mut FTS5API` and pass the pointer's own
        // (null) VALUE instead, so fts5() had nowhere to write and `p_fts5_api` stayed null.
        let rc = unsafe {
            self.routines.bind_pointer(
                self.stmt,
                (&raw mut *target).cast::<c_void>(),
                c"fts5_api_ptr".as_ptr(),
            )
        };
        if rc == SQLITE_OK { Ok(()) } else { Err(rc) }
    }

    fn step(&mut self) {
        unsafe { self.routines.step(self.stmt) };
    }

    fn finalize(mut self) -> Result<(), c_int> {
        let stmt = core::mem::replace(&mut self.stmt, null_mut());
        let rc = unsafe { self.routines.finalize(stmt) };
        if rc == SQLITE_OK { Ok(()) } else { Err(rc) }
    }
}

impl<R: SqliteRoutines> Drop for PreparedStatement<'_, R> {
    fn drop(&mut self) {
        if !self.stmt.is_null() {
            unsafe { self.routines.finalize(self.stmt) };
        }
    }
}

/// Registers `lindera_tokenizer` with FTS5 on the connection `db`.
///
/// The tables of the tokenizer take a clone of `tokenizer` when it is given, and otherwise the
/// configuration that `LINDERA_CONFIG_FILE` names. The argument `config` of `tokenize` takes the
/// place of either.
///
/// Performs these steps:
/// 1. Validates SQLite version (requires >= 3.20.0)
/// 2. Retrieves FTS5 API pointer via SQL query
/// 3. Validates FTS5 API version
/// 4. Registers the Lindera tokenizer with FTS5
///
/// Uses a special SQLite query `SELECT fts5(?1)` with a bound pointer to retrieve
/// the FTS5 API structure. This is the standard method for extensions to access FTS5.
///
/// # Errors
///
/// - [`SQLITE_MISUSE`] - SQLite older than 3.20.0, or FTS5 older than its API version 2
/// - [`SQLITE_INTERNAL`] - A table of routines without a routine, or no FTS5 API structure
/// - Any other code - The result code of a routine of SQLite, or of `xCreateTokenizer`, that
///   fails, such as the preparation of `SELECT fts5(?1)` on an SQLite without FTS5
///
/// # Safety
///
/// `db` is an open connection of the SQLite that `routines` calls.
pub unsafe fn register(
    routines: &impl SqliteRoutines,
    db: *mut Sqlite3,
    tokenizer: Option<Tokenizer>,
) -> Result<(), c_int> {
    check_sqlite_version(routines.libversion_number()?)?;

    let mut stmt = unsafe { PreparedStatement::new(routines, db, c"SELECT fts5(?1)")? };
    let mut p_fts5_api = null_mut::<FTS5API>();
    stmt.bind_fts5_pointer(&mut p_fts5_api)?;
    stmt.step();
    stmt.finalize()?;

    let fts5_api = unsafe { p_fts5_api.as_ref() }.ok_or(SQLITE_INTERNAL)?;
    ensure_fts5_api_version(fts5_api)?;
    register_lindera_tokenizer(fts5_api, tokenizer)
}

/// Refuses an SQLite older than 3.20.0 ([`MIN_SQLITE_VERSION_NUMBER`]), given the number of its
/// version, with [`SQLITE_MISUSE`].
fn check_sqlite_version(version_number: c_int) -> Result<(), c_int> {
    if version_number < MIN_SQLITE_VERSION_NUMBER {
        Err(SQLITE_MISUSE)
    } else {
        Ok(())
    }
}

fn ensure_fts5_api_version(fts5_api: &FTS5API) -> Result<(), c_int> {
    // Accept any API at or above the version this crate targets, rather than an exact match.
    //
    // SQLite 3.47.0 raised `fts5_api.iVersion` from 2 to 3 (adding `fts5_tokenizer_v2` with
    // `xCreateTokenizer_v2` / `xFindTokenizer_v2`), so an equality test rejects every SQLite
    // released since. The change is purely additive — `xCreateTokenizer`, the only entry point
    // this crate uses, is unchanged and keeps its position in the struct, with the v2 members
    // appended after `xCreateFunction`. Only an OLDER API, missing members we rely on, is a
    // genuine mismatch.
    if fts5_api.i_version >= FTS5_API_VERSION {
        Ok(())
    } else {
        Err(SQLITE_MISUSE)
    }
}

/// Registers `lindera_tokenizer` with `fts5_api`.
///
/// A given `tokenizer` goes to FTS5 as the context of the tokenizer, which
/// [`fts5_create_lindera_tokenizer`] clones for each table and [`fts5_destroy_icu_module`] frees.
fn register_lindera_tokenizer(
    fts5_api: &FTS5API,
    tokenizer: Option<Tokenizer>,
) -> Result<(), c_int> {
    let mut methods = Fts5TokenizerApi {
        x_create: fts5_create_lindera_tokenizer,
        x_delete: fts5_delete_lindera_tokenizer,
        x_tokenize: lindera_fts5_tokenize,
    };
    let context = tokenizer.map_or(null_mut(), |tokenizer| {
        Box::into_raw(Box::new(tokenizer)).cast::<c_void>()
    });

    let rc = (fts5_api.x_create_tokenizer)(
        fts5_api,
        c"lindera_tokenizer".as_ptr() as *const u8,
        context,
        &mut methods,
        fts5_destroy_icu_module,
    );
    if rc == SQLITE_OK {
        Ok(())
    } else {
        // FTS5 calls xDestroy only for a tokenizer it has registered (fts5NewTokenizerModule of
        // sqlite3.c), so the context of one it has not is freed here.
        fts5_destroy_icu_module(context);
        Err(rc)
    }
}

/// Creates a new Lindera tokenizer instance.
///
/// Called by SQLite FTS5 when creating a table with `tokenize='lindera_tokenizer'`.
/// Allocates and initializes a new [`Fts5Tokenizer`] instance.
///
/// # Parameters
///
/// - `p_context` - The context of the tokenizer: null, or the tokenizer given to [`register`],
///   which the table takes a clone of
/// - `az_arg` - The arguments of `tokenize` after the name of the tokenizer, which
///   [`tokenizer_from_arguments_with`] reads
/// - `n_arg` - Number of arguments
/// - `fts5_tokenizer` - Output pointer to receive the new tokenizer instance
///
/// # Returns
///
/// - [`SQLITE_OK`] - Tokenizer created successfully
/// - [`SQLITE_ERROR`] - Wrong arguments, or a configuration, named by `config` or by
///   `LINDERA_CONFIG_FILE`, that is missing or does not make a tokenizer
///
/// # Memory Management
///
/// The tokenizer is allocated on the heap using `Box` and converted to a raw pointer.
/// It will be freed later by [`fts5_delete_lindera_tokenizer`].
///
/// # Safety
///
/// Writes to the raw pointer `fts5_tokenizer`. The caller (SQLite) must ensure
/// the pointer is valid and properly aligned.
#[cfg_attr(feature = "extension", unsafe(no_mangle))]
pub extern "C" fn fts5_create_lindera_tokenizer(
    p_context: *mut c_void,
    az_arg: *const *const c_uchar,
    n_arg: c_int,
    fts5_tokenizer: *mut *mut Fts5Tokenizer,
) -> c_int {
    let mut arguments = Vec::new();
    for index in 0..n_arg.max(0) as usize {
        let argument = unsafe { *az_arg.add(index) };
        if argument.is_null() {
            return SQLITE_ERROR;
        }
        let argument = unsafe { CStr::from_ptr(argument as *const c_char) };
        arguments.push(argument.to_string_lossy().into_owned());
    }
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    // The context is null, or the tokenizer that `register_lindera_tokenizer` boxed, which lives
    // until FTS5 calls `fts5_destroy_icu_module` when the connection closes.
    let registered = unsafe { p_context.cast::<Tokenizer>().as_ref() };
    let tokenizer = match tokenizer_from_arguments_with(&arguments, registered) {
        Ok(tokenizer) => Box::new(tokenizer),
        Err(code) => return code,
    };
    unsafe {
        *fts5_tokenizer = Box::into_raw(tokenizer);
    }

    SQLITE_OK
}

/// Deletes a Lindera tokenizer instance.
///
/// Called by SQLite FTS5 when dropping a table or closing the database.
/// Properly deallocates the tokenizer instance created by [`fts5_create_lindera_tokenizer`].
///
/// # Parameters
///
/// - `fts5_tokenizer` - Pointer to the tokenizer instance to delete
///
/// # Safety
///
/// This function reconstructs a `Box` from the raw pointer and drops it, which
/// deallocates the memory. The pointer must be:
/// - Previously created by [`fts5_create_lindera_tokenizer`]
/// - Not already freed
/// - Not used after this call
#[cfg_attr(feature = "extension", unsafe(no_mangle))]
pub extern "C" fn fts5_delete_lindera_tokenizer(fts5_tokenizer: *mut Fts5Tokenizer) {
    let tokenizer = unsafe { Box::from_raw(fts5_tokenizer) };
    drop(tokenizer);
}

/// Frees the context of the tokenizer module: the tokenizer given to [`register`], if any.
///
/// Called by FTS5 when the connection closes, and by the registration when FTS5 fails to
/// register the tokenizer. The context of the loadable extension is null, and nothing is freed.
///
/// # Parameters
///
/// - `module` - Null, or the context that `register_lindera_tokenizer` made
///
/// # Note
///
/// The function name references "icu" for historical reasons but applies to
/// the Lindera tokenizer module.
#[cfg_attr(feature = "extension", unsafe(no_mangle))]
pub extern "C" fn fts5_destroy_icu_module(module: *mut c_void) {
    if !module.is_null() {
        // A context that is not null is the tokenizer that `register_lindera_tokenizer` boxed,
        // and it is freed once: by FTS5 for a registered tokenizer, and by the registration for
        // one that FTS5 has not registered.
        drop(unsafe { Box::from_raw(module.cast::<Tokenizer>()) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks the bound of the versions of SQLite that the tokenizer registers with: 3.20.0,
    /// whose number is 3020000.
    #[test]
    fn it_refuses_an_sqlite_older_than_3_20_0() {
        // 3.19.999 does not exist, but its number is the last one before 3.20.0.
        assert_eq!(check_sqlite_version(3_019_999), Err(SQLITE_MISUSE));
        assert_eq!(check_sqlite_version(3_019_004), Err(SQLITE_MISUSE));
        assert_eq!(check_sqlite_version(3_020_000), Ok(()));
        // The version that libsqlite3-sys bundles.
        assert_eq!(check_sqlite_version(3_054_001), Ok(()));
    }

    /// The result code of `xCreateTokenizer` that the fake FTS5 returns: `SQLITE_NOMEM`, as
    /// FTS5 does when it cannot allocate the module of the tokenizer.
    const SQLITE_NOMEM: c_int = 7;

    extern "C" fn refusing_create_tokenizer(
        _fts5_api: *const FTS5API,
        _z_name: *const c_uchar,
        _p_context: *mut c_void,
        _fts5_tokenizer: *mut Fts5TokenizerApi,
        _x_destroy: extern "C" fn(module: *mut c_void),
    ) -> c_int {
        SQLITE_NOMEM
    }

    /// Reports the tokenizer that FTS5 refuses to register, rather than the success of the
    /// registration, and frees the given tokenizer, which FTS5 does not free then.
    #[test]
    fn it_reports_a_tokenizer_that_fts5_refuses_to_register() {
        let fts5_api = FTS5API {
            i_version: FTS5_API_VERSION,
            x_create_tokenizer: refusing_create_tokenizer,
        };
        assert_eq!(
            register_lindera_tokenizer(&fts5_api, None),
            Err(SQLITE_NOMEM)
        );
        let tokenizer = crate::load_tokenizer().expect("the tokenizer of LINDERA_CONFIG_FILE");
        assert_eq!(
            register_lindera_tokenizer(&fts5_api, Some(tokenizer)),
            Err(SQLITE_NOMEM)
        );
    }
}
