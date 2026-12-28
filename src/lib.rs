//! # lindera-sqlite
//!
//! A SQLite FTS5 (Full-Text Search 5) tokenizer extension that provides support for
//! Chinese, Japanese, and Korean (CJK) text analysis using the Lindera morphological analyzer.
//!
//! The guides for users and for developers are at <https://lindera.github.io/lindera-sqlite/>.
//!
//! ## Features
//!
//! - **CJK Language Support**: Tokenizes Chinese, Japanese, and Korean text using Lindera
//! - **Multiple Dictionaries**: Supports various embedded dictionaries (IPADIC, UniDic, JUMAN, ko-dic, CC-CEDICT, Jieba)
//! - **Configurable**: Uses YAML configuration for character filters and token filters
//! - **SQLite Integration**: Seamlessly integrates with SQLite's FTS5 full-text search
//!
//! ## Usage
//!
//! ### Building the Extension
//!
//! ```bash
//! cargo rustc --release --lib --crate-type cdylib
//! ```
//!
//! ### Setting Up Configuration
//!
//! Set the `LINDERA_CONFIG_FILE` environment variable to point to your Lindera configuration file:
//!
//! ```bash
//! export LINDERA_CONFIG_FILE=./resources/lindera.yml
//! ```
//!
//! ### Loading in SQLite
//!
//! ```sql
//! .load ./target/release/liblindera_sqlite lindera_fts5_tokenizer_init
//! ```
//!
//! ### Creating an FTS5 Table
//!
//! ```sql
//! CREATE VIRTUAL TABLE example USING fts5(content, tokenize='lindera_tokenizer');
//! ```
//!
//! ### A Configuration for Each Table
//!
//! The arguments of `tokenize` after the name of the tokenizer give a table a configuration file
//! of its own, `config <path>`, in place of the one of `LINDERA_CONFIG_FILE`, and make a string of
//! a query find the documents with any of its tokens, `query any` (see
//! [`tokenizer_from_arguments`]). With the configurations of the dependency pairs, a table can
//! index the pairs of the text of another:
//!
//! ```sql
//! CREATE VIRTUAL TABLE pairs USING fts5(text,
//!     tokenize = "lindera_tokenizer config 'resources/lindera-dependency-pairs.yml' query any");
//! ```
//!
//! ### Searching
//!
//! ```sql
//! INSERT INTO example(content) VALUES ('日本語の全文検索');
//! SELECT * FROM example WHERE content MATCH '検索';
//! ```
//!
//! ### Linking into a Rust Application
//!
//! Without the feature `extension`, on by default, the crate links into an application that links
//! SQLite, such as one with the bundled SQLite of rusqlite, and registers the tokenizer with a
//! [`Tokenizer`] that the application makes, with no configuration file:
//! `register_tokenizer(db, tokenizer)` on the connection `db` (`sqlite3*`), and
//! `register_auto_extension(tokenizer)` on every connection that the process opens after it.
//!
//! ```toml
//! [dependencies]
//! lindera = "7.4"
//! lindera-sqlite = { version = "7.4.3", default-features = false, features = ["embed-ipadic"] }
//! rusqlite = { version = "0.44", features = ["bundled"] }
//! ```
//!
//! The feature `extension` turns on the feature `loadable_extension` of libsqlite3-sys for the
//! whole build, with which rusqlite does not compile.
//!
//! ## Architecture
//!
//! This library provides a C ABI interface for SQLite to use Lindera as a custom FTS5 tokenizer.
//! The main components are:
//!
//! - [`load_tokenizer`]: Initializes a Lindera tokenizer with configuration
//! - [`lindera_fts5_tokenize`]: C-compatible entry point for tokenization (called by SQLite)
//! - Internal tokenization logic that converts text to tokens and calls back to SQLite

extern crate alloc;

mod common;
#[cfg(feature = "extension")]
mod extension;
mod fts5;
#[cfg(not(feature = "extension"))]
mod in_process;
#[cfg(all(target_os = "emscripten", not(feature = "extension")))]
mod wasm;

use std::path::Path;

use libc::{c_char, c_int, c_uchar, c_void};

use lindera::analysis::tokenizer::{Tokenizer, TokenizerBuilder};

pub use crate::common::*;
#[cfg(not(feature = "extension"))]
pub use crate::in_process::{register_auto_extension, register_tokenizer};

/// Loads and initializes a Lindera tokenizer.
///
/// This function creates a new Lindera tokenizer using the configuration specified
/// by the `LINDERA_CONFIG_FILE` environment variable. The configuration file controls
/// segmentation mode, character filters, and token filters.
///
/// Without `LINDERA_CONFIG_FILE`, Lindera reads its former name, `LINDERA_CONFIG_PATH`, with a
/// warning, and without either an empty configuration, which names no dictionary and makes no
/// tokenizer.
///
/// # Returns
///
/// - `Ok(Tokenizer)` - Successfully initialized tokenizer
/// - `Err(c_int)` - Returns [`SQLITE_ERROR`] if tokenizer creation fails, as
///   [`load_tokenizer_from`] does
///
/// # Errors
///
/// This function will return an error if:
/// - The tokenizer builder cannot be created (e.g., a configuration file that cannot be read)
/// - The tokenizer cannot be built from the builder (e.g., no configuration file at all)
///
/// Error messages are written to stderr for debugging purposes.
///
/// # Examples
///
/// Set the configuration path environment variable before loading:
///
/// ```bash
/// export LINDERA_CONFIG_FILE=./resources/lindera.yml
/// ```
///
/// Then load the tokenizer:
///
/// ```no_run
/// # use lindera_sqlite::load_tokenizer;
/// let tokenizer = load_tokenizer().expect("Failed to load tokenizer");
/// ```
#[inline]
pub fn load_tokenizer() -> Result<Tokenizer, c_int> {
    let builder = TokenizerBuilder::new().map_err(|e| {
        eprintln!("Failed to create tokenizer builder: {e}");
        SQLITE_ERROR
    })?;
    let tokenizer = builder.build().map_err(|e| {
        eprintln!("Failed to create tokenizer: {e}");
        SQLITE_ERROR
    })?;

    Ok(tokenizer)
}

/// Loads a Lindera tokenizer from the configuration file `path`, in place of the file that
/// `LINDERA_CONFIG_FILE` names.
///
/// # Errors
///
/// Returns [`SQLITE_ERROR`] when the file cannot be read or does not make a tokenizer. The cause
/// goes to the standard error.
pub fn load_tokenizer_from(path: &Path) -> Result<Tokenizer, c_int> {
    let builder = TokenizerBuilder::from_file(path).map_err(|e| {
        eprintln!(
            "lindera_tokenizer: failed to read the configuration {}: {e}",
            path.display()
        );
        SQLITE_ERROR
    })?;
    builder.build().map_err(|e| {
        eprintln!(
            "lindera_tokenizer: failed to make a tokenizer from {}: {e}",
            path.display()
        );
        SQLITE_ERROR
    })
}

/// Makes the tokenizer of a table from the arguments of its option `tokenize`, the words after
/// `lindera_tokenizer`:
///
/// - `config <path>`: the configuration file of the table. A relative path is read from the
///   working directory of the process. Without it, the file that `LINDERA_CONFIG_FILE` names, or,
///   on a connection that an application registered the tokenizer on with a tokenizer of its own
///   (`register_tokenizer` or `register_auto_extension` without the feature `extension`), a clone
///   of that tokenizer.
/// - `query any`: the tokens of a string of a query go to one position, as synonyms of one
///   another, so that the string finds the documents with any of them, in place of the phrase of
///   them. FTS5 then counts, for the IDF of the string, the documents with any of its tokens.
///
/// ```sql
/// CREATE VIRTUAL TABLE pairs USING fts5(text,
///     tokenize = "lindera_tokenizer config 'resources/lindera-dependency-pairs.yml' query any");
/// ```
///
/// # Errors
///
/// Returns [`SQLITE_ERROR`] for an unknown word, a word given twice, a word without its value,
/// or a configuration, of `config` or of [`load_tokenizer`] without it, that is missing or does
/// not make a tokenizer. FTS5 reports any of them as `error in tokenizer constructor`, so the
/// cause goes to the standard error.
pub fn tokenizer_from_arguments(arguments: &[&str]) -> Result<Fts5Tokenizer, c_int> {
    tokenizer_from_arguments_with(arguments, None)
}

/// Makes the tokenizer of a table from the arguments of its option `tokenize`, as
/// [`tokenizer_from_arguments`] does, with a clone of `registered`, when it is given, in place of
/// the configuration of `LINDERA_CONFIG_FILE`. The argument `config` takes the place of either.
pub(crate) fn tokenizer_from_arguments_with(
    arguments: &[&str],
    registered: Option<&Tokenizer>,
) -> Result<Fts5Tokenizer, c_int> {
    let fail = |message: String| {
        eprintln!("lindera_tokenizer: {message}");
        SQLITE_ERROR
    };
    let mut config: Option<&str> = None;
    let mut query_any = false;
    let mut words = arguments.iter().copied();
    while let Some(word) = words.next() {
        if word != "config" && word != "query" {
            return Err(fail(format!(
                "unknown argument {word:?}: the arguments are config <path> and query any"
            )));
        }
        let value = words
            .next()
            .ok_or_else(|| fail(format!("the argument {word:?} has no value")))?;
        let given_twice = match word {
            "config" => config.replace(value).is_some(),
            _ if value != "any" => {
                return Err(fail(format!(
                    "unknown value {value:?} of the argument \"query\": it is \"any\""
                )));
            }
            _ => std::mem::replace(&mut query_any, true),
        };
        if given_twice {
            return Err(fail(format!("the argument {word:?} is given twice")));
        }
    }
    let tokenizer = match (config, registered) {
        (Some(path), _) => load_tokenizer_from(Path::new(path))?,
        // The clone shares the dictionary, which Lindera keeps behind an `Arc`.
        (None, Some(registered)) => registered.clone(),
        (None, None) => load_tokenizer()?,
    };
    Ok(Fts5Tokenizer {
        tokenizer,
        query_any,
    })
}

/// C-compatible FTS5 tokenization function.
///
/// This is the main entry point called by SQLite's FTS5 extension to tokenize text.
/// It follows the FTS5 tokenizer API specification and provides panic safety by catching
/// any Rust panics that might occur during tokenization.
///
/// # Parameters
///
/// - `tokenizer` - Pointer to the [`Fts5Tokenizer`] instance
/// - `p_ctx` - Context pointer passed to the token callback function
/// - `flags` - Tokenization flags: [`FTS5_TOKENIZE_QUERY`] for the text of a query
/// - `p_text` - Pointer to the input text buffer (UTF-8 encoded)
/// - `n_text` - Length of the input text in bytes
/// - `x_token` - Callback function invoked for each token found
///
/// # Returns
///
/// - [`SQLITE_OK`] - Tokenization completed successfully
/// - [`SQLITE_INTERNAL`] - An internal error occurred (including panics)
/// - Other SQLite error codes propagated from the token callback
///
/// # Safety
///
/// This function is marked as `unsafe(no_mangle)` and `extern "C"` for FFI compatibility.
/// It wraps the internal tokenization logic with panic catching to prevent unwinding
/// across the FFI boundary, which would be undefined behavior.
///
/// The caller must ensure:
/// - `tokenizer` points to a valid [`Fts5Tokenizer`] instance
/// - `p_text` points to valid UTF-8 data of length `n_text`
/// - `x_token` is a valid function pointer
///
/// # C API Example
///
/// ```c
/// // Called by SQLite FTS5 when tokenizing text
/// int rc = lindera_fts5_tokenize(
///     tokenizer,
///     context,
///     0,
///     "日本語テキスト",
///     strlen("日本語テキスト"),
///     my_token_callback
/// );
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lindera_fts5_tokenize(
    tokenizer: *mut Fts5Tokenizer,
    p_ctx: *mut c_void,
    flags: c_int,
    p_text: *const c_char,
    n_text: c_int,
    x_token: TokenFunction,
) -> c_int {
    crate::common::ffi_panic_boundary(|| {
        lindera_fts5_tokenize_internal(tokenizer, p_ctx, flags, p_text, n_text, x_token)?;
        Ok(())
    })
}

/// Internal tokenization implementation.
///
/// Performs the actual tokenization of input text and invokes the callback function
/// for each token produced. This function handles UTF-8 validation, tokenization,
/// and error propagation.
///
/// # Parameters
///
/// - `tokenizer` - Pointer to the [`Fts5Tokenizer`] instance
/// - `p_ctx` - Context pointer to pass to the token callback
/// - `flags` - Tokenization flags: [`FTS5_TOKENIZE_QUERY`] for the text of a query
/// - `p_text` - Raw pointer to UTF-8 encoded text
/// - `n_text` - Length of text in bytes
/// - `x_token` - Callback function to invoke for each token
///
/// # Returns
///
/// - `Ok(())` - All tokens processed successfully
/// - `Err(SQLITE_OK)` - Invalid UTF-8 input (treated as success to keep database accessible)
/// - `Err(SQLITE_INTERNAL)` - Tokenization failed
/// - `Err(code)` - Error code returned by the token callback
///
/// # Safety
///
/// This function performs unsafe operations:
/// - Dereferences raw pointers (`tokenizer`, `p_text`)
/// - Creates slices from raw pointer and length
///
/// The caller must ensure all pointers are valid and properly aligned.
///
/// # Error Handling
///
/// - **UTF-8 Errors**: Mapped to [`SQLITE_OK`] to prevent database inaccessibility
/// - **Tokenization Errors**: Return [`SQLITE_INTERNAL`]
/// - **Callback Errors**: Propagated immediately, stopping tokenization
///
/// # Token Callback Protocol
///
/// For each token, the callback is invoked with:
/// - `p_ctx` - Context pointer (unchanged)
/// - Flags: 0, but [`FTS5_TOKEN_COLOCATED`] for the second token of a query and the ones after
///   it, when the table has `query any` (see [`tokenizer_from_arguments`])
/// - Token surface as C string pointer
/// - Token length in bytes
/// - Byte offset of token start in original text
/// - Byte offset of token end in original text
#[inline]
fn lindera_fts5_tokenize_internal(
    tokenizer: *mut Fts5Tokenizer,
    p_ctx: *mut c_void,
    flags: c_int,
    p_text: *const c_char,
    n_text: c_int,
    x_token: TokenFunction,
) -> Result<(), c_int> {
    if n_text <= 0 {
        return Ok(());
    }

    let input = unsafe { InputText::from_raw_parts(p_text, n_text)? };
    let tokenizer = unsafe { tokenizer.as_mut() }.ok_or(SQLITE_INTERNAL)?;
    let callback = crate::common::TokenCallback::new(p_ctx, x_token);
    let colocated = tokenizer.query_any && flags & FTS5_TOKENIZE_QUERY != 0;

    let tokens = tokenizer
        .tokenizer
        .tokenize(input.as_str())
        .map_err(|_| SQLITE_INTERNAL)?;
    for (index, token) in tokens.iter().enumerate() {
        let token_flags = if colocated && index > 0 {
            FTS5_TOKEN_COLOCATED
        } else {
            0
        };
        callback.emit_with(
            token_flags,
            token.surface.as_bytes(),
            token.byte_start,
            token.byte_end,
        )?;
    }

    Ok(())
}

struct InputText<'a> {
    text: &'a str,
}

impl<'a> InputText<'a> {
    unsafe fn from_raw_parts(ptr: *const c_char, len: c_int) -> Result<Self, c_int> {
        let slice = unsafe { core::slice::from_raw_parts(ptr as *const c_uchar, len as usize) };
        let text = core::str::from_utf8(slice).map_err(|_| SQLITE_OK)?;
        Ok(Self { text })
    }

    fn as_str(&self) -> &str {
        self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" fn token_callback(
        ctx: *mut c_void,
        flags: c_int,
        token: *const c_char,
        token_len: c_int,
        start: c_int,
        end: c_int,
    ) -> c_int {
        assert_eq!(flags, 0);

        let tokens_ptr = ctx as *mut _ as *mut Vec<(String, c_int, c_int)>;
        let tokens = unsafe { tokens_ptr.as_mut() }.expect("tokens pointer");
        let slice =
            unsafe { core::slice::from_raw_parts(token as *const c_uchar, token_len as usize) };
        let token = String::from_utf8(slice.to_vec()).expect("Expected utf-8 token");

        tokens.push((token, start, end));

        SQLITE_OK
    }

    /// Returns the tokens of `input` as FTS5 receives them: the surface and the byte offsets of
    /// each, in the order of the calls of the token callback.
    fn emit(tokenizer: &mut Fts5Tokenizer, input: &str) -> Vec<(String, c_int, c_int)> {
        let mut tokens: Vec<(String, c_int, c_int)> = vec![];
        lindera_fts5_tokenize_internal(
            tokenizer,
            &mut tokens as *mut _ as *mut c_void,
            0,
            input.as_bytes().as_ptr() as *const c_char,
            input.len() as i32,
            token_callback,
        )
        .expect("tokenize internal should not fail");
        tokens
    }

    /// Returns the surfaces of the tokens [`emit`] returns.
    #[cfg(any(
        feature = "embed-ipadic",
        feature = "embed-unidic",
        feature = "embed-jumandic"
    ))]
    fn surfaces(tokenizer: &mut Fts5Tokenizer, input: &str) -> Vec<String> {
        emit(tokenizer, input)
            .into_iter()
            .map(|(surface, _, _)| surface)
            .collect()
    }

    /// Returns the path of a configuration in `resources/`.
    #[cfg(any(
        feature = "embed-ipadic",
        feature = "embed-unidic",
        feature = "embed-jumandic"
    ))]
    fn config_path(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join(name)
    }

    /// Builds a tokenizer from a configuration in `resources/`, rather than from the file
    /// `LINDERA_CONFIG_FILE` names, so that each test reads the configuration it checks.
    #[cfg(any(
        feature = "embed-ipadic",
        feature = "embed-unidic",
        feature = "embed-jumandic"
    ))]
    fn fts5_tokenizer_from(name: &str) -> Fts5Tokenizer {
        let tokenizer = TokenizerBuilder::from_file(&config_path(name))
            .and_then(|builder| builder.build())
            .unwrap_or_else(|e| panic!("{name} should build a tokenizer: {e}"));
        Fts5Tokenizer::new(tokenizer)
    }

    #[test]
    fn it_emits_segments() {
        let input = "Ｌｉｎｄｅｒａは形態素解析ｴﾝｼﾞﾝです。ユーザー辞書も利用可能です。";

        let mut tokenizer = Fts5Tokenizer::new(load_tokenizer().unwrap());

        assert_eq!(
            emit(&mut tokenizer, input),
            [
                ("lindera", 0, 21),
                ("形態素", 24, 33),
                ("解析", 33, 39),
                ("エンジン", 39, 54),
                ("ユーザ", 63, 75),
                ("辞書", 75, 81),
                ("利用", 84, 90),
                ("可能", 90, 96)
            ]
            .map(|(s, start, end)| (s.to_owned(), start, end))
        );
    }

    #[test]
    fn it_ignores_invalid_utf8() {
        let input = b"\xc3\x28";
        let mut tokens: Vec<(String, c_int, c_int)> = vec![];

        let mut tokenizer = Fts5Tokenizer::new(load_tokenizer().unwrap());
        assert_eq!(
            lindera_fts5_tokenize_internal(
                &mut tokenizer,
                &mut tokens as *mut _ as *mut c_void,
                0,
                input.as_ptr() as *const c_char,
                input.len() as i32,
                token_callback,
            )
            .expect_err("tokenize internal should not fail"),
            SQLITE_OK
        );

        assert_eq!(tokens, []);
    }

    /// The flag of `xTokenize` for the text of a document (`FTS5_TOKENIZE_DOCUMENT`).
    const FTS5_TOKENIZE_DOCUMENT: c_int = 0x0004;

    extern "C" fn flags_callback(
        ctx: *mut c_void,
        flags: c_int,
        token: *const c_char,
        token_len: c_int,
        _start: c_int,
        _end: c_int,
    ) -> c_int {
        let tokens_ptr = ctx as *mut _ as *mut Vec<(String, c_int)>;
        let tokens = unsafe { tokens_ptr.as_mut() }.expect("tokens pointer");
        let slice =
            unsafe { core::slice::from_raw_parts(token as *const c_uchar, token_len as usize) };
        let token = String::from_utf8(slice.to_vec()).expect("Expected utf-8 token");
        tokens.push((token, flags));
        SQLITE_OK
    }

    /// Returns the tokens of `input`, tokenized with the flags `xTokenize` is called with, and
    /// the flags of each token.
    fn emit_flags(
        tokenizer: &mut Fts5Tokenizer,
        flags: c_int,
        input: &str,
    ) -> Vec<(String, c_int)> {
        let mut tokens: Vec<(String, c_int)> = vec![];
        lindera_fts5_tokenize_internal(
            tokenizer,
            &mut tokens as *mut _ as *mut c_void,
            flags,
            input.as_bytes().as_ptr() as *const c_char,
            input.len() as i32,
            flags_callback,
        )
        .expect("tokenize internal should not fail");
        tokens
    }

    #[test]
    fn it_reads_the_arguments_of_tokenize() {
        assert!(
            !tokenizer_from_arguments(&[])
                .expect("no argument")
                .query_any
        );
        assert!(
            tokenizer_from_arguments(&["query", "any"])
                .expect("query any")
                .query_any
        );

        let wrong: [&[&str]; 6] = [
            &["bogus"],
            &["config"],
            &["query"],
            &["query", "phrase"],
            &["query", "any", "query", "any"],
            &["config", "resources/missing.yml"],
        ];
        for arguments in wrong {
            assert_eq!(
                tokenizer_from_arguments(arguments).err(),
                Some(SQLITE_ERROR),
                "{arguments:?}"
            );
        }
    }

    #[test]
    fn it_puts_the_tokens_of_a_query_at_one_position_with_query_any() {
        let input = "形態素解析エンジン";
        let mut any = tokenizer_from_arguments(&["query", "any"]).expect("query any");
        let query = emit_flags(&mut any, FTS5_TOKENIZE_QUERY, input);
        assert!(query.len() > 1, "{query:?}");
        assert_eq!(query[0].1, 0);
        assert!(
            query[1..]
                .iter()
                .all(|(_, flags)| *flags == FTS5_TOKEN_COLOCATED),
            "{query:?}"
        );

        // The text of a document keeps a position for each token.
        let document = emit_flags(&mut any, FTS5_TOKENIZE_DOCUMENT, input);
        assert!(
            document.iter().all(|(_, flags)| *flags == 0),
            "{document:?}"
        );
        // So does a query of a table without query any.
        let mut phrase = tokenizer_from_arguments(&[]).expect("no argument");
        let query = emit_flags(&mut phrase, FTS5_TOKENIZE_QUERY, input);
        assert!(query.iter().all(|(_, flags)| *flags == 0), "{query:?}");
    }

    #[cfg(all(feature = "embed-ipadic", feature = "embed-unidic"))]
    #[test]
    fn it_reads_the_configuration_that_config_names() {
        // LINDERA_CONFIG_FILE names the IPADIC configuration, and config the UniDic one.
        let path = config_path("lindera-unidic.yml");
        let path = path.to_str().expect("a path in UTF-8");
        let mut from_config = tokenizer_from_arguments(&["config", path]).expect("config");
        let mut unidic = fts5_tokenizer_from("lindera-unidic.yml");
        let mut from_environment = tokenizer_from_arguments(&[]).expect("no argument");

        let input = "Linderaは形態素解析エンジンです。";
        assert_eq!(
            surfaces(&mut from_config, input),
            surfaces(&mut unidic, input)
        );
        assert_ne!(
            surfaces(&mut from_config, input),
            surfaces(&mut from_environment, input)
        );
    }

    /// A table on a connection that an application registered a tokenizer on takes a clone of
    /// it, in place of the configuration of `LINDERA_CONFIG_FILE`, unless `config` names one.
    #[cfg(all(feature = "embed-ipadic", feature = "embed-unidic"))]
    #[test]
    fn it_takes_the_registered_tokenizer_unless_config_names_a_configuration() {
        // LINDERA_CONFIG_FILE names the IPADIC configuration, and the registered tokenizer is the
        // UniDic one, which tokenizes the input differently.
        let registered = fts5_tokenizer_from("lindera-unidic.yml").tokenizer;
        let mut unidic = fts5_tokenizer_from("lindera-unidic.yml");
        let mut ipadic = fts5_tokenizer_from("lindera.yml");
        let input = "Linderaは形態素解析エンジンです。";
        assert_ne!(surfaces(&mut unidic, input), surfaces(&mut ipadic, input));

        let mut from_registered =
            tokenizer_from_arguments_with(&["query", "any"], Some(&registered))
                .expect("the registered tokenizer");
        assert!(from_registered.query_any);
        assert_eq!(
            surfaces(&mut from_registered, input),
            surfaces(&mut unidic, input)
        );

        let path = config_path("lindera.yml");
        let path = path.to_str().expect("a path in UTF-8");
        let mut from_config =
            tokenizer_from_arguments_with(&["config", path], Some(&registered)).expect("config");
        assert_eq!(
            surfaces(&mut from_config, input),
            surfaces(&mut ipadic, input)
        );

        // The registered tokenizer does not make wrong arguments right.
        assert_eq!(
            tokenizer_from_arguments_with(&["bogus"], Some(&registered)).err(),
            Some(SQLITE_ERROR)
        );
    }

    #[cfg(feature = "embed-ipadic")]
    #[test]
    fn it_removes_particles_and_brackets_with_the_ipadic_config() {
        let mut tokenizer = fts5_tokenizer_from("lindera.yml");

        // 「 is 記号,括弧開 and 」 is 記号,括弧閉; は, を and と are particles.
        assert_eq!(
            surfaces(&mut tokenizer, "彼は「本を読んだ」と言った。"),
            ["彼", "本", "読ん", "言っ"]
        );
        // ので, て, けれど and が are 助詞,接続助詞.
        assert_eq!(
            surfaces(
                &mut tokenizer,
                "雨なので傘を差して出かけたけれど、すぐ止んだ。"
            ),
            ["雨", "傘", "差し", "出かけ", "すぐ", "止ん"]
        );
        assert_eq!(
            surfaces(&mut tokenizer, "ホテルは高いが、朝食は安い。"),
            ["ホテル", "高い", "朝食", "安い"]
        );
        // β, a Greek letter, is 記号,アルファベット and stays; Ｃ is C after the NFKC
        // normalization, an unknown word, and c after the filter `lowercase`.
        assert_eq!(
            surfaces(&mut tokenizer, "ビタミンＣとβカロテンを摂る。"),
            ["ビタミン", "c", "β", "カロテン", "摂る"]
        );
    }

    #[cfg(feature = "embed-ipadic")]
    #[test]
    fn it_converts_numbers_in_kanji_and_leaves_the_counter_with_the_ipadic_config() {
        let mut tokenizer = fts5_tokenizer_from("lindera.yml");

        // A number in kanji becomes the same token as in Arabic numerals, and its counter,
        // 名詞,接尾,助数詞, is a token of its own, so that 35本 and 三十五本 find each other.
        let cases: [(&str, &[&str]); 9] = [
            ("三本", &["3", "本"]),
            ("3本", &["3", "本"]),
            ("三十五本", &["35", "本"]),
            ("35本", &["35", "本"]),
            ("二千二十六年", &["2026", "年"]),
            ("一万円", &["10000", "円"]),
            ("百二十三", &["123"]),
            // IPADIC has 一つ and 十二月 as words of their own, which are not 名詞,数.
            ("一つ", &["一つ"]),
            ("十二月", &["十二月"]),
        ];
        // Collects every case that fails, so that the message shows all of them.
        let wrong: Vec<(&str, Vec<String>)> = cases
            .iter()
            .filter_map(|(input, expected)| {
                let got = surfaces(&mut tokenizer, input);
                (got != *expected).then_some((*input, got))
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[cfg(feature = "embed-ipadic")]
    #[test]
    fn it_keeps_the_known_limits_of_the_numbers_with_the_ipadic_config() {
        let mut tokenizer = fts5_tokenizer_from("lindera.yml");

        // Two numbers side by side are read as one: 二三日, a few days, becomes 23 days.
        assert_eq!(surfaces(&mut tokenizer, "二三日"), ["23", "日"]);
        // 万 without a number before it is ten thousand.
        assert_eq!(surfaces(&mut tokenizer, "万円"), ["10000", "円"]);
        // 十分 alone is 十 and the counter 分, ten minutes, while the 十分 of 十分な説明 is a word
        // of IPADIC that is not 名詞,数: the query 十分 does not find 十分な説明.
        assert_eq!(surfaces(&mut tokenizer, "十分"), ["10", "分"]);
        assert_eq!(surfaces(&mut tokenizer, "十分な説明"), ["十分", "説明"]);
    }

    #[cfg(feature = "embed-ipadic")]
    #[test]
    fn it_lowers_the_case_and_drops_the_symbols_with_the_ipadic_config() {
        let mut tokenizer = fts5_tokenizer_from("lindera.yml");

        let cases: [(&str, &[&str]); 13] = [
            ("Linderaを使う", &["lindera", "使う"]),
            ("ＬＩＮＤＥＲＡを使う", &["lindera", "使う"]),
            // IPADIC gives an ASCII symbol the part of speech 名詞,サ変接続, which holds words such
            // as 検索 too. The NFKC normalization makes ASCII ones of the full-width ， and ？.
            ("東京,大阪", &["東京", "大阪"]),
            ("東京，大阪", &["東京", "大阪"]),
            ("検索？", &["検索"]),
            // Symbols in a row are one token: !? and ++.
            ("本当！？", &["本当"]),
            ("C++を学ぶ", &["c", "学ぶ"]),
            // The symbols still keep the numbers beside them apart.
            ("3.5本", &["3", "5", "本"]),
            ("1,200円", &["1", "200", "円"]),
            // IPADIC makes one token of an ASCII symbol and the 。, 、 or 」 beside it, and of the
            // ...... that …… is after the NFKC normalization and the 。 after it.
            ("面白い（笑）。", &["面白い", "笑"]),
            ("そうか……。", &["そう"]),
            // A known limit: IPADIC has Tシャツ, and not tシャツ, and the filter `lowercase` runs
            // after the text is split.
            ("Tシャツ", &["tシャツ"]),
            ("tシャツ", &["t", "シャツ"]),
        ];
        let mut wrong: Vec<(String, Vec<String>)> = cases
            .iter()
            .filter_map(|(input, expected)| {
                let got = surfaces(&mut tokenizer, input);
                (got != *expected).then_some((input.to_string(), got))
            })
            .collect();
        // Every ASCII symbol, and every other symbol that the stop tags remove when it is alone and
        // that IPADIC makes one token of with an ASCII one, so that none is missing from `mapping`.
        let others = "£‐―‖‘’“”′※←↑→↓−■□▲△▼▽◆◇○◎●★☆、。〃〈〉《》「」『』【】〒〓〔〕〜";
        let inputs = ('!'..='~')
            .filter(char::is_ascii_punctuation)
            .map(|symbol| format!("東京{symbol}大阪"))
            .chain(
                others
                    .chars()
                    .flat_map(|other| [format!("東京!{other}大阪"), format!("東京{other}!大阪")]),
            );
        wrong.extend(inputs.filter_map(|input| {
            let got = surfaces(&mut tokenizer, &input);
            (got != ["東京", "大阪"]).then_some((input, got))
        }));
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[cfg(feature = "embed-unidic")]
    #[test]
    fn it_removes_particles_auxiliary_verbs_and_punctuation_with_the_unidic_config() {
        let mut tokenizer = fts5_tokenizer_from("lindera-unidic.yml");

        // は and も are 助詞,係助詞; です is 助動詞; 。 is 補助記号,句点.
        assert_eq!(
            surfaces(
                &mut tokenizer,
                "Ｌｉｎｄｅｒａは形態素解析ｴﾝｼﾞﾝです。ユーザー辞書も利用可能です。"
            ),
            [
                "Lindera",
                "形態",
                "素",
                "解析",
                "エンジン",
                "ユーザ",
                "辞書",
                "利用",
                "可能"
            ]
        );
        // The brackets are 補助記号,括弧開 and 補助記号,括弧閉.
        assert_eq!(
            surfaces(&mut tokenizer, "彼は「本を読んだ」と言った。"),
            ["彼", "本", "読ん", "言っ"]
        );
        // The letters, which UniDic gives one by one, are 記号,文字 and stay; ― is 補助記号,一般.
        assert_eq!(
            surfaces(&mut tokenizer, "ＣＤ―ＲＯＭを１２３枚買った"),
            ["C", "D", "R", "O", "M", "1", "2", "3", "枚", "買っ"]
        );
    }

    #[cfg(feature = "embed-jumandic")]
    #[test]
    fn it_removes_particles_conjunctions_and_symbols_with_the_jumandic_config() {
        let mut tokenizer = fts5_tokenizer_from("lindera-jumandic.yml");

        // しかし is 接続詞; 、, 「, 」 and 。 are 特殊; は and の are particles. です is 判定詞,
        // which conjugates and is not among the stop tags.
        assert_eq!(
            surfaces(&mut tokenizer, "しかし、「東京」は日本の首都です。"),
            ["東京", "日本", "首都", "です"]
        );
        // ※ is 特殊,記号; を is 助詞,格助詞 and ね 助詞,終助詞.
        assert_eq!(surfaces(&mut tokenizer, "※本を読むね。"), ["本", "読む"]);
    }

    #[cfg(all(feature = "embed-ipadic", feature = "embed-dependency-ipadic"))]
    #[test]
    fn it_emits_the_same_tokens_with_the_dependency_filter() {
        // `TokenizerBuilder` cannot put a token filter first, where `japanese_dependency` has to
        // be, so the filter is inserted into the text of the IPADIC configuration.
        // A checkout on Windows may have CRLF line endings.
        let config = std::fs::read_to_string(config_path("lindera.yml"))
            .expect("lindera.yml should read")
            .replace("\r\n", "\n");
        let marker = "\ntoken_filters:\n";
        assert_eq!(config.matches(marker).count(), 1);
        let config = config.replacen(
            marker,
            "\ntoken_filters:\n  - kind: \"japanese_dependency\"\n    args:\n      model: \"embedded://ipadic\"\n",
            1,
        );
        let path = std::env::temp_dir().join(format!(
            "lindera-sqlite-dependency-{}.yml",
            std::process::id()
        ));
        std::fs::write(&path, config).expect("the configuration should be written");
        let built = TokenizerBuilder::from_file(&path).and_then(|builder| builder.build());
        std::fs::remove_file(&path).expect("the configuration should be removed");
        let tokenizer = built.expect("a build with the filter should load the configuration");

        // The filter ran: it wrote a dependency on every token.
        let text = "彼は「本を読んだ」と言った。";
        let tokens = tokenizer.tokenize(text).expect("the text should tokenize");
        assert!(!tokens.is_empty());
        assert!(tokens.iter().all(|token| token.dependency().is_some()));

        // And FTS5 receives the same tokens as without it.
        let mut with_filter = Fts5Tokenizer::new(tokenizer);
        let mut without_filter = fts5_tokenizer_from("lindera.yml");
        for text in [
            "Ｌｉｎｄｅｒａは形態素解析ｴﾝｼﾞﾝです。ユーザー辞書も利用可能です。",
            "彼は「本を読んだ」と言った。",
            "ＣＤ―ＲＯＭを１２３枚買った",
        ] {
            assert_eq!(
                emit(&mut with_filter, text),
                emit(&mut without_filter, text),
                "{text}"
            );
        }
    }
}
