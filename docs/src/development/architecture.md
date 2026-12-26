# Architecture

The crate registers one tokenizer, `lindera_tokenizer`, with FTS5, and gives FTS5 the tokens that a tokenizer of Lindera finds. The tokenizer is reached in three ways, which share everything but the way to call SQLite.

## The modules

| Module | What it has |
| --- | --- |
| `src/lib.rs` | The tokenizer of a table from the arguments of `tokenize` (`tokenizer_from_arguments`), the loading of a configuration (`load_tokenizer`, `load_tokenizer_from`), and the tokenization that FTS5 calls (`lindera_fts5_tokenize`) |
| `src/fts5.rs` | The registration with FTS5 (`register`), and the functions that FTS5 calls to create and to delete the tokenizer of a table. `SqliteRoutines` stands for the functions of SQLite that the registration calls |
| `src/extension.rs` | The loadable extension: its entry point, `lindera_fts5_tokenizer_init`, and the table of routines that SQLite gives it. With the feature `extension` |
| `src/in_process.rs` | The registration in an application that links SQLite: `register_tokenizer` and `register_auto_extension`. Without the feature `extension` |
| `src/wasm.rs` | The registration in SQLite WASM: `lindera_sqlite_wasm_init`. For the target `wasm32-unknown-emscripten`, without the feature `extension` |
| `src/common.rs` | The constants of SQLite and of FTS5, the tokenizer of a table (`Fts5Tokenizer`), the callback of the tokens, and the boundary that keeps a panic from unwinding into C |
| `wasm/lindera_sqlite.js` | The loader of the extension into SQLite WASM, and the part of the C library that the extension needs there, above all the files |

The documentation of each module, on [docs.rs](https://docs.rs/lindera-sqlite), and in the source, has the details.

## Three registrations

| | Loadable extension | Application | SQLite WASM |
| --- | --- | --- | --- |
| Feature `extension` | On | Off | Off |
| Started by | `.load`, or `sqlite3_load_extension`, which calls `lindera_fts5_tokenizer_init` | `register_tokenizer` on one connection, or `register_auto_extension` on every connection opened after it | `loadLindera` of `lindera_sqlite.js`, which calls `lindera_sqlite_wasm_init`, an auto extension |
| Calls SQLite through | The table of routines that SQLite passes to the entry point | The functions of the SQLite linked into the application, through libsqlite3-sys | The functions of SQLite WASM, which the module imports |
| Tokenizer of a table without `config` | From `LINDERA_CONFIG_FILE` | A clone of the registered tokenizer | From the file that the option `configFile` of `loadLindera` names |

SQLite WASM has no `sqlite3_load_extension`. `lindera_sqlite.js` instantiates the extension, a side module of Emscripten, on the memory and the function table of SQLite WASM, as the dynamic linker of Emscripten does, and gives it the functions of the C library that SQLite WASM does not export. The files that the extension reads are in the memory of the page, given with `files.write`.

## From a table to its tokens

1. **Registration**: the entry point refuses an SQLite older than 3.20.0. It gets the `fts5_api` of the connection with `SELECT fts5(?1)` and `sqlite3_bind_pointer`, refuses an API older than version 2, and calls its `xCreateTokenizer` with the name `lindera_tokenizer`. An application gives its tokenizer as the context of the registration.
2. **Creation**: when a connection makes or opens a table of `lindera_tokenizer`, FTS5 calls `fts5_create_lindera_tokenizer` with the arguments of `tokenize` after the name. `tokenizer_from_arguments_with` reads them: `config` loads the file, or else the registered tokenizer is cloned, or else `LINDERA_CONFIG_FILE` is loaded. A wrong argument, or a configuration that does not load, returns `SQLITE_ERROR`, which FTS5 reports as `error in tokenizer constructor`, so the cause goes to the standard error.
3. **Tokenization**: for each text that is indexed or queried, FTS5 calls `lindera_fts5_tokenize`, which tokenizes the text with Lindera and calls the callback of FTS5 once for each token, with its surface and its byte offsets in the text. With `query any`, the tokens of a query after the first have the flag `FTS5_TOKEN_COLOCATED`, so that FTS5 takes them at the position of the first. A text that is not UTF-8 gives no token, and no error, so that the database stays usable.
4. **Deletion**: FTS5 calls `fts5_delete_lindera_tokenizer` when the table is closed, and `fts5_destroy_icu_module` when the connection is, which frees the registered tokenizer.

The entry point of the loadable extension, the one of the auto extension, and the tokenization run inside `ffi_panic_boundary`, which turns a panic into `SQLITE_INTERNAL`.

A connection keeps a table, and its tokenizer, open until the connection closes: a change of the configuration file takes effect in a connection opened after it ([When a change takes effect](../guide/configuration.md#when-a-change-takes-effect)).
