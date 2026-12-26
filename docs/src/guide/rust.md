# Rust Applications

An application in Rust can link lindera-sqlite into its own binary, with the SQLite that rusqlite bundles, in place of loading the extension from a file. It turns off the default features of lindera-sqlite, which make the loadable extension, and registers the tokenizer with a tokenizer of Lindera that it makes in code, with no configuration file. lindera-sqlite has the functions from 7.4.1.

```toml
[dependencies]
lindera = "7.4"
lindera-sqlite = { version = "7.4.3", default-features = false, features = ["embed-ipadic"] }
rusqlite = { version = "0.44", features = ["bundled"] }
```

`register_tokenizer` registers `lindera_tokenizer` on one connection:

```rust
use lindera::analysis::tokenizer::Tokenizer;
use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use rusqlite::Connection;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dictionary = load_dictionary("embedded://ipadic")?;
    let tokenizer = Tokenizer::new(Segmenter::new(Mode::Normal, dictionary, None));

    let connection = Connection::open_in_memory()?;
    // SAFETY: the handle is the one of an open connection of the SQLite that rusqlite bundles.
    unsafe { lindera_sqlite::register_tokenizer(connection.handle().cast(), tokenizer) }
        .map_err(|code| format!("the tokenizer did not register: {code}"))?;

    connection.execute_batch(
        "CREATE VIRTUAL TABLE example USING fts5(content, tokenize = 'lindera_tokenizer');
         INSERT INTO example (content) VALUES ('日本語の全文検索');",
    )?;
    let content: String = connection.query_row(
        "SELECT content FROM example WHERE example MATCH '検索'",
        [],
        |row| row.get(0),
    )?;
    println!("{content}");
    Ok(())
}
```

`register_auto_extension` registers it, with `sqlite3_auto_extension`, on every connection that the process opens after the call:

```rust
lindera_sqlite::register_auto_extension(tokenizer)
    .map_err(|code| format!("the tokenizer did not register: {code}"))?;

// Every connection opened from here on has lindera_tokenizer.
let connection = Connection::open_in_memory()?;
```

Both print `日本語の全文検索`, and the binary needs no shared library of SQLite or of lindera-sqlite.

- A table of `lindera_tokenizer` takes a clone of the registered tokenizer, which shares its dictionary, and does not read `LINDERA_CONFIG_FILE`. The arguments of `tokenize` work as with the extension: `config <path>` gives a table the configuration of the file in place of the registered tokenizer, and `query any` is the same.
- A second call of `register_auto_extension` takes the place of the tokenizer for the connections opened after it. A connection opened before the first call does not have the tokenizer.
- The index of a table in a database file is made with the registered tokenizer, so every process that opens the file has to register the same tokenizer, as every process that loads the extension has to name the same configuration.
- The tokenizer can have the character filters and token filters of a configuration: the `TokenizerBuilder` of Lindera makes one from a configuration in code, and `lindera_sqlite::load_tokenizer_from` from a file.
- The functions return the result code of SQLite when the registration fails, such as `SQLITE_MISUSE` for a null connection or an SQLite older than 3.20.0.
- The application uses the same Lindera 7 as lindera-sqlite, so that the `Tokenizer` it makes is the type that the functions take, and a rusqlite of the libsqlite3-sys of lindera-sqlite, 0.41, as rusqlite 0.44 is: Cargo links one libsqlite3-sys into a build, and fails to resolve the dependencies of an application with another. lindera-sqlite 7.4.1 is on libsqlite3-sys 0.40, as rusqlite 0.43 is, and Cargo picks it for an application on rusqlite 0.43.
- With the default features of lindera-sqlite left on, they turn on the feature `loadable_extension` of libsqlite3-sys for the whole build, and rusqlite does not compile: `error[E0308]: mismatched types` in `rusqlite-0.44.0/src/auto_extension.rs`.

The tests in [`e2e/tests/in_process.rs`](https://github.com/lindera/lindera-sqlite/blob/main/e2e/tests/in_process.rs) and [`e2e/tests/in_process_auto_extension.rs`](https://github.com/lindera/lindera-sqlite/blob/main/e2e/tests/in_process_auto_extension.rs) register the tokenizer in these two ways.
