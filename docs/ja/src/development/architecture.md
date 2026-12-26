# アーキテクチャ

crate は FTS5 にトークナイザー `lindera_tokenizer` を 1 つ登録し、Lindera のトークナイザーが見つけたトークンを FTS5 に渡します。トークナイザーには 3 つの経路で届き、SQLite の呼び方以外はすべて共通です。

## モジュール

| モジュール | 中身 |
| --- | --- |
| `src/lib.rs` | `tokenize` の引数からの表のトークナイザー（`tokenizer_from_arguments`）、設定の読み込み（`load_tokenizer`、`load_tokenizer_from`）、FTS5 が呼ぶ分かち書き（`lindera_fts5_tokenize`） |
| `src/fts5.rs` | FTS5 への登録（`register`）と、FTS5 が表のトークナイザーを作る・破棄するときに呼ぶ関数。`SqliteRoutines` は、登録が呼ぶ SQLite の関数を表します |
| `src/extension.rs` | 読み込める拡張。入口の関数 `lindera_fts5_tokenizer_init` と、SQLite が渡すルーチンの表。feature `extension` があるとき |
| `src/in_process.rs` | SQLite をリンクするアプリケーションでの登録。`register_tokenizer` と `register_auto_extension`。feature `extension` がないとき |
| `src/wasm.rs` | SQLite WASM での登録。`lindera_sqlite_wasm_init`。target `wasm32-unknown-emscripten` で、feature `extension` がないとき |
| `src/common.rs` | SQLite と FTS5 の定数、表のトークナイザー（`Fts5Tokenizer`）、トークンのコールバック、panic が C に巻き戻らないようにする境界 |
| `wasm/lindera_sqlite.js` | 拡張を SQLite WASM に読み込むローダーと、拡張がそこで必要とする C ライブラリの部分（主にファイル） |

詳しくは、[docs.rs](https://docs.rs/lindera-sqlite) とソースにある各モジュールのドキュメントにあります。

## 3 つの登録

| | 読み込める拡張 | アプリケーション | SQLite WASM |
| --- | --- | --- | --- |
| feature `extension` | 有効 | 無効 | 無効 |
| 始まり | `.load` か `sqlite3_load_extension` が `lindera_fts5_tokenizer_init` を呼ぶ | 1 つの接続への `register_tokenizer`、または呼び出しの後に開くすべての接続への `register_auto_extension` | `lindera_sqlite.js` の `loadLindera` が、auto extension の `lindera_sqlite_wasm_init` を呼ぶ |
| SQLite の呼び方 | SQLite が入口の関数に渡すルーチンの表 | libsqlite3-sys を通して、アプリケーションにリンクした SQLite の関数 | モジュールが import する SQLite WASM の関数 |
| `config` のない表のトークナイザー | `LINDERA_CONFIG_FILE` から | 登録したトークナイザーの複製 | `loadLindera` のオプション `configFile` が指定するファイルから |

SQLite WASM には `sqlite3_load_extension` がありません。`lindera_sqlite.js` は、Emscripten の動的リンカーと同じく、Emscripten の side module である拡張を SQLite WASM のメモリーと関数テーブルの上にインスタンス化し、SQLite WASM が export しない C ライブラリの関数を渡します。拡張が読むファイルはページのメモリーの中にあり、`files.write` で渡します。

## 表からトークンまで

1. **登録**: 入口の関数は、3.20.0 より古い SQLite を断ります。`SELECT fts5(?1)` と `sqlite3_bind_pointer` で接続の `fts5_api` を取り、版 2 より古い API を断り、その `xCreateTokenizer` を名前 `lindera_tokenizer` で呼びます。アプリケーションは、登録のコンテキストとして自分のトークナイザーを渡します。
2. **作成**: 接続が `lindera_tokenizer` の表を作るか開くと、FTS5 は `tokenize` の名前の後の引数を付けて `fts5_create_lindera_tokenizer` を呼びます。`tokenizer_from_arguments_with` が引数を読みます。`config` があればそのファイルを読み込み、なければ登録したトークナイザーを複製し、それもなければ `LINDERA_CONFIG_FILE` を読み込みます。引数が誤っているか、設定を読み込めないと `SQLITE_ERROR` を返し、FTS5 は `error in tokenizer constructor` と報告するので、原因は標準エラーに出します。
3. **分かち書き**: 索引に入れるテキストとクエリのテキストごとに、FTS5 は `lindera_fts5_tokenize` を呼びます。この関数は Lindera でテキストを分かち書きし、トークンごとに、その表層形とテキストの中のバイト位置を付けて FTS5 のコールバックを呼びます。`query any` では、クエリの 2 つ目以降のトークンにフラグ `FTS5_TOKEN_COLOCATED` を付け、FTS5 が 1 つ目と同じ位置で扱うようにします。UTF-8 でないテキストは、データベースを使い続けられるように、エラーにせずトークンを返しません。
4. **破棄**: FTS5 は、表を閉じるときに `fts5_delete_lindera_tokenizer` を、接続を閉じるときに `fts5_destroy_icu_module` を呼び、後者が登録したトークナイザーを解放します。

読み込める拡張の入口の関数、auto extension の入口の関数、分かち書きは `ffi_panic_boundary` の中で動き、panic を `SQLITE_INTERNAL` に変えます。

接続は、表とそのトークナイザーを接続を閉じるまで開いておくので、設定ファイルの変更は、その後に開いた接続で反映されます（[変更が反映される時点](../guide/configuration.md#変更が反映される時点)）。
