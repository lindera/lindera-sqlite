# ビルド

## ツール

| ツール | 用途 |
| --- | --- |
| Rust（stable）と Cargo | すべて |
| Make | 以下の target |
| Git | ソース |
| Python 3 | E2E テストに必要な `make dictionary` が、Lindera のアーカイブの展開に使う |
| curl | `make dictionary` がダウンロードに使う |
| Emscripten 6.0.9、`jq`、Rust の target `wasm32-unknown-emscripten` | `make wasm`。[SQLite WASM](../guide/wasm.md#例の実行) を参照 |

Windows では、Make を Git Bash で実行します。レシピは、ワークフローと同じく POSIX シェルのコマンドです。

target を付けずに `make` を実行すると、target の一覧が出ます。`make help` も同じです。

## 拡張のビルド

```sh
git clone https://github.com/lindera/lindera-sqlite.git
cd lindera-sqlite
make build
```

`make build` は、リリースと同じく release モードで拡張をビルドし、`target/release` に書き出します。

| プラットフォーム | ファイル |
| --- | --- |
| Linux | `target/release/liblindera_sqlite.so` |
| macOS | `target/release/liblindera_sqlite.dylib` |
| Windows | `target/release/lindera_sqlite.dll` |

`make build` は `make release`、つまり `cargo rustc --release --lib --crate-type cdylib` を実行します。`cargo build --release` のように、`Cargo.toml` のもう 1 つの crate type `rlib` を同じ rustc の呼び出しに含めると、Cargo は release プロファイルのリンク時最適化を、警告なしで省きます。

`make debug` は、debug モードで `target/debug` に拡張をビルドし、ビルドの時間が短く済みます。

## feature

`FEATURES` を付けると、既定の feature に加えて、組み込む辞書（[辞書の組み込み](../guide/embedded_dictionaries.md)）や係り受けのモデル（[係り受け解析](../guide/dependency.md#feature)）などの feature で拡張をビルドします。複数の feature はカンマで区切ります。

```sh
make build FEATURES=embed-ipadic,embed-dependency-ipadic
```

| feature | 働き |
| --- | --- |
| `extension`（既定で有効） | 読み込める拡張。入口の関数 `lindera_fts5_tokenizer_init` を持ち、SQLite が渡すルーチンの表を通して SQLite を呼びます。無効にすると、crate は SQLite をリンクするアプリケーションに組み込めます（[Rust のアプリケーション](../guide/rust.md)） |
| `dependency`（既定で有効） | トークンフィルター `japanese_dependency`。モデルはファイルから読みます |
| `embed-*` | 拡張に組み込む辞書やモデル |

## ビルドが書き出すファイル

| ディレクトリ | 中身 | 消す target |
| --- | --- | --- |
| `target/` | crate のビルド | `make clean` |
| `e2e/target/`、`examples/rust/target/`、`eval/target/` | ほかのパッケージのビルド | `make clean` |
| `target/wasm/` | `make wasm` のパッケージ `lindera-sqlite-wasm` | `make clean` |
| `.tmp/` | `make dictionary` の辞書とモデル、その設定 | `make clean-all` |
| `.venv/` | `make configure` の、例の Python | `make clean-all` |

ルート、`e2e`、`examples/rust`、`eval` は 4 つのパッケージで、1 つの workspace ではなく、それぞれ `Cargo.lock` と `target` ディレクトリを持ちます。1 つのビルドにすると Cargo は libsqlite3-sys の feature をまとめますが、`e2e` と `examples/rust` が使う rusqlite は、ルートの feature `extension` が有効にする feature `loadable_extension` ではコンパイルできません。`eval` は、parquet への依存がほかのビルドに届かないように分けています。
