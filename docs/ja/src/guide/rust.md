# Rust のアプリケーション

Rust のアプリケーションは、拡張をファイルから読み込む代わりに、rusqlite が組み込む SQLite と一緒に lindera-sqlite を自分のバイナリに組み込めます。拡張を作る lindera-sqlite の既定の feature を無効にし、設定ファイルを使わずに、コードで作った Lindera のトークナイザーでトークナイザーを登録します。これらの関数は lindera-sqlite 7.4.1 からあります。

```toml
[dependencies]
lindera = "7.4"
lindera-sqlite = { version = "7.4.3", default-features = false, features = ["embed-ipadic"] }
rusqlite = { version = "0.44", features = ["bundled"] }
```

`register_tokenizer` は、1 つの接続に `lindera_tokenizer` を登録します。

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

`register_auto_extension` は、`sqlite3_auto_extension` で、呼び出しの後にプロセスが開くすべての接続に登録します。

```rust
lindera_sqlite::register_auto_extension(tokenizer)
    .map_err(|code| format!("the tokenizer did not register: {code}"))?;

// Every connection opened from here on has lindera_tokenizer.
let connection = Connection::open_in_memory()?;
```

どちらも `日本語の全文検索` を表示し、バイナリは SQLite や lindera-sqlite の共有ライブラリを必要としません。

- `lindera_tokenizer` の表は、登録したトークナイザーの複製を使います。複製は辞書を共有し、`LINDERA_CONFIG_FILE` は読みません。`tokenize` の引数は拡張と同じく働きます。`config <path>` は、登録したトークナイザーの代わりに、ファイルの設定を表に与え、`query any` も同じです。
- `register_auto_extension` をもう一度呼ぶと、その後に開く接続のトークナイザーが置き換わります。最初の呼び出しより前に開いた接続には、トークナイザーがありません。
- データベースのファイルの表の索引は、登録したトークナイザーで作られます。拡張を読み込むどのプロセスも同じ設定を指定するのと同じく、そのファイルを開くどのプロセスも同じトークナイザーを登録します。
- トークナイザーには、設定の文字フィルターとトークンフィルターを持たせられます。Lindera の `TokenizerBuilder` はコードの設定から、`lindera_sqlite::load_tokenizer_from` はファイルから作ります。
- 登録に失敗すると、関数は SQLite の結果コードを返します。たとえば、接続が null のときや、SQLite が 3.20.0 より古いときの `SQLITE_MISUSE` です。
- アプリケーションは、作った `Tokenizer` が関数の受け取る型になるように lindera-sqlite と同じ Lindera 7 を使い、rusqlite 0.44 のように、lindera-sqlite と同じ libsqlite3-sys 0.41 を使う rusqlite を使います。Cargo は 1 つのビルドに libsqlite3-sys を 1 つだけリンクし、別の版を使うアプリケーションの依存関係は解決できません。lindera-sqlite 7.4.1 は、rusqlite 0.43 と同じ libsqlite3-sys 0.40 を使い、rusqlite 0.43 のアプリケーションでは Cargo がこちらを選びます。
- lindera-sqlite の既定の feature を残すと、ビルド全体で libsqlite3-sys の feature `loadable_extension` が有効になり、rusqlite がコンパイルできません。`rusqlite-0.44.0/src/auto_extension.rs` で `error[E0308]: mismatched types` になります。

[`e2e/tests/in_process.rs`](https://github.com/lindera/lindera-sqlite/blob/main/e2e/tests/in_process.rs) と [`e2e/tests/in_process_auto_extension.rs`](https://github.com/lindera/lindera-sqlite/blob/main/e2e/tests/in_process_auto_extension.rs) のテストは、この 2 つの方法でトークナイザーを登録します。
