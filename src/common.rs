//! Common types and constants shared across the extension.
//!
//! This module defines the fundamental types and constants used for FFI communication
//! between Rust and SQLite's C API.

use core::convert::TryFrom;

use libc::{c_char, c_int, c_void};

use lindera::analysis::tokenizer::Tokenizer;

// sqlite3.h

/// SQLite success status code.
///
/// Returned by functions to indicate successful completion.
/// Value: 0
pub const SQLITE_OK: c_int = 0;

/// SQLite internal error status code.
///
/// Indicates an internal error in SQLite or the extension.
/// Used when unexpected errors occur during tokenization or initialization.
/// Value: 2
pub const SQLITE_INTERNAL: c_int = 2;

/// SQLite misuse error status code.
///
/// Indicates the library is being used incorrectly.
/// Used when version requirements are not met.
/// Value: 21
pub const SQLITE_MISUSE: c_int = 21;

/// SQLite error status code.
///
/// Returned by the tokenizer constructor for wrong arguments of `tokenize`.
/// Value: 1
pub const SQLITE_ERROR: c_int = 1;

/// The flag of `xTokenize` for the text of a query (`FTS5_TOKENIZE_QUERY` of `fts5.h`).
pub const FTS5_TOKENIZE_QUERY: c_int = 0x0001;

/// The flag of a token at the position of the token before it, as a synonym of it
/// (`FTS5_TOKEN_COLOCATED` of `fts5.h`).
pub const FTS5_TOKEN_COLOCATED: c_int = 0x0001;

/// Wrapper for Lindera tokenizer used in FTS5.
///
/// This structure wraps the Lindera [`Tokenizer`] for use in the FTS5 tokenizer API.
/// Each FTS5 table using the Lindera tokenizer will have its own instance of this struct.
///
/// # Memory Management
///
/// Instances are heap-allocated in `fts5_create_lindera_tokenizer` and deallocated in
/// `fts5_delete_lindera_tokenizer`, the functions that the extension registers with FTS5 to create
/// and to delete a tokenizer.
pub struct Fts5Tokenizer {
    /// The underlying Lindera tokenizer instance.
    pub tokenizer: Tokenizer,
    /// Whether the tokens of a string of a query go to one position, so that the string finds the
    /// documents with any of them (the argument `query any` of `tokenize`).
    pub query_any: bool,
}

impl Fts5Tokenizer {
    /// A tokenizer whose query strings are phrases of their tokens, as FTS5 makes them.
    pub fn new(tokenizer: Tokenizer) -> Self {
        Self {
            tokenizer,
            query_any: false,
        }
    }
}

/// Convenience wrapper around SQLite's token callback.
///
/// This helper keeps the unsafe FFI boundary localized and provides
/// clear intent when emitting tokens from Rust back into SQLite.
pub struct TokenCallback {
    context: *mut c_void,
    function: TokenFunction,
}

impl TokenCallback {
    /// Creates a new callback wrapper using the opaque context pointer
    /// and the C callback function provided by SQLite.
    pub const fn new(context: *mut c_void, function: TokenFunction) -> Self {
        Self { context, function }
    }

    /// Emits a token back to SQLite, returning any propagated SQLite
    /// status code as an error.
    pub fn emit(&self, token: &[u8], byte_start: usize, byte_end: usize) -> Result<(), c_int> {
        self.emit_with(0, token, byte_start, byte_end)
    }

    /// Emits a token with the flags `FTS5_TOKEN_*` of `flags`.
    pub fn emit_with(
        &self,
        flags: c_int,
        token: &[u8],
        byte_start: usize,
        byte_end: usize,
    ) -> Result<(), c_int> {
        let token_len = cast_usize_to_c_int(token.len())?;
        let start = cast_usize_to_c_int(byte_start)?;
        let end = cast_usize_to_c_int(byte_end)?;

        let status = (self.function)(
            self.context,
            flags,
            token.as_ptr() as *const c_char,
            token_len,
            start,
            end,
        );

        if status == SQLITE_OK {
            Ok(())
        } else {
            Err(status)
        }
    }
}

fn cast_usize_to_c_int(value: usize) -> Result<c_int, c_int> {
    c_int::try_from(value).map_err(|_| SQLITE_INTERNAL)
}

/// Runs an operation behind a panic boundary suitable for the SQLite FFI.
///
/// Any panic is translated to [`SQLITE_INTERNAL`], mirroring SQLite's
/// expectation that FFI callbacks never unwind across the boundary.
pub fn ffi_panic_boundary<F>(operation: F) -> c_int
where
    F: FnOnce() -> Result<(), c_int>,
{
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(operation)) {
        Ok(Ok(())) => SQLITE_OK,
        Ok(Err(code)) => code,
        Err(_) => SQLITE_INTERNAL,
    }
}

/// Token callback function type.
///
/// This type represents the callback function provided by SQLite FTS5 for each token
/// produced during tokenization. The extension calls this function once per token.
///
/// # Parameters
///
/// - `p_ctx` - Context pointer passed through from the tokenization call
/// - `t_flags` - Token flags: 0, or [`FTS5_TOKEN_COLOCATED`] for a token of a query of a table
///   with `query any` that goes to the position of the token before it
/// - `p_token` - Pointer to the token text (UTF-8 encoded)
/// - `n_token` - Length of the token in bytes
/// - `i_start` - Byte offset where the token starts in the original text
/// - `i_end` - Byte offset where the token ends in the original text
///
/// # Returns
///
/// - [`SQLITE_OK`] - Token processed successfully, continue tokenization
/// - Other codes - Error occurred, stop tokenization
///
/// # Example Flow
///
/// ```text
/// Input: "日本語" (9 bytes in UTF-8)
///
/// Callback 1: token="日本", n_token=6, i_start=0, i_end=6
/// Callback 2: token="語",   n_token=3, i_start=6, i_end=9
/// ```
pub type TokenFunction = extern "C" fn(
    p_ctx: *mut c_void,
    t_flags: c_int,
    p_token: *const c_char,
    n_token: c_int,
    i_start: c_int,
    i_end: c_int,
) -> c_int;
