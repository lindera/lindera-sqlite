# テスト

## target

| target | 実行するもの |
| --- | --- |
| `make test` | `embed-cjk` の辞書を組み込んだクレートの単体テストと、例の文書とクエリを読む、Rust の例のライブラリの単体テスト |
| `make e2e` | debug モードで拡張をビルドし、E2E テストを実行した後、プロセスに組み込んだトークナイザーのテストを実行する |
| `make e2e-release` | 同じことを、release モードでビルドした拡張で行う |
| `make test_debug`、`make test_release` | 最後のビルドが `target/debug` か `target/release` に残した拡張で、ビルドせずに E2E テストを実行する |
| `make test-features` | 辞書と係り受けのフィルターの feature を必要とするテストと、ドキュメントが示す出力の照合 |
| `make test-wasm` | SQLite WASM 用の拡張をビルドし、拡張とその例を Chrome でテストする |

## E2E テスト

パッケージ `e2e` は、ビルドした拡張を rusqlite の SQLite に読み込み、索引に入れて検索します。`make e2e` は `target/debug` に拡張をビルドし、その拡張で `make test_debug` を実行します。辞書には IPADIC とそれ用の係り受けのフィルターのモデルを使い、`make dictionary` が Lindera のリリースから `.tmp` にダウンロードします。テストは辞書をファイルから読むので、拡張の `FEATURES` は何でもかまいません。

続けて、テストのプロセスに lindera-sqlite を組み込み、テストがコードで作ったトークナイザーを登録し、`LINDERA_CONFIG_FILE` なしで索引に入れて検索します（[Rust のアプリケーション](../guide/rust.md)）。

| `e2e/tests` のテスト | 確かめること |
| --- | --- |
| `load_extension.rs` | `make dictionary` の設定で、拡張が読み込まれ、その表が索引に入れて検索し、一致した単語に印を付けられる。[共通のファイル](#lindera-duckdb-と-lindera-tantivy-との共通のファイル)のクエリで、期待どおりの文書が見つかる |
| `missing_configuration.rs` | 設定のない表が `error in tokenizer constructor` で失敗する |
| `in_process.rs` | `register_tokenizer`。feature `in-process` を付ける |
| `in_process_auto_extension.rs` | `register_auto_extension`。feature `in-process` を付ける |
| `dependency_pair_indexes.rs` | [ペアの索引](../guide/dependency_pairs.md#ペアの索引)の文、クエリ、出力。feature `dependency-pair-indexes` を付ける |

## lindera-duckdb と lindera-tantivy との共通のファイル

lindera-sqlite、[lindera-duckdb](https://github.com/lindera/lindera-duckdb)、[lindera-tantivy](https://github.com/lindera/lindera-tantivy) は、IPADIC 用の同じ設定を持ち、同じ文、文書、クエリでテストします。結果が違えば、エンジンの違いか不具合です。

| ファイル | 内容 |
| --- | --- |
| `resources/lindera.yml` | 設定 |
| `resources/shared/tokens.tsv` | 文と、そのトークン |
| `resources/shared/documents.tsv` | 検索する文書 |
| `resources/shared/queries.tsv` | クエリと、そのすべての語を含む文書 |

`resources/lindera.yml` の単体テストは `tokens.tsv` を読み、`load_extension.rs` は文書とクエリを読みます。`query any` を付けた検索のように FTS5 だけにあるものは、`load_extension.rs` の別のテストで確かめます。`examples/cli/lindera.yml` は、辞書をディレクトリで指定し、同じフィルターを持ちます。フィルターを変えるときは、両方のファイルを変えます。片方だけを変えると、`load_extension.rs` のテストが失敗します。

これらのファイルは、1 バイトも違わないように、3 つのリポジトリで一緒に変えます。次のコマンドは lindera-duckdb のファイルと比べ、同じなら何も表示しません。

```sh
curl -fsSL https://raw.githubusercontent.com/lindera/lindera-duckdb/main/resources/shared/tokens.tsv | cmp - resources/shared/tokens.tsv
```

`examples/documents.tsv` と `examples/queries.tsv` は、係り受けのペアの例が使う別のファイルです。

## ドキュメントの出力

`make test-features` は、テストの feature を付けた拡張も `target/debug` にビルドし、ドキュメントが示す出力を、そのビルドの出力と照らします。

- [係り受けのペアでの検索](https://github.com/lindera/lindera-sqlite/blob/main/examples/rust/README.md)の例を IPADIC で実行し、出力を、`examples/rust/README.md` の目印 `<!-- the output of dependency_pairs -->` と `<!-- end of the output of dependency_pairs -->` の間の出力と比べます。
- テスト `dependency_pair_indexes` は、[ペアの索引](../guide/dependency_pairs.md#ペアの索引)の文とクエリをページに書かれたとおりに実行し、出力をページの出力と比べます。文とクエリは、`docs/src/guide/dependency_pairs.md` の目印 `<!-- the statements of dependency_pair_indexes -->` などの間から読み、`docs/ja/src/guide/dependency_pairs.md` が同じブロックを持つことも確かめます。
- 最後に、[重みの計測](../guide/measuring_weights.md)のプログラム `eval` のテストを実行します。その 1 つは、例の最初のクエリについて例の文書の特徴を計算し、例とページの出力と照らします。

例や文を変えたら、ページの出力も変えます。

## SQLite WASM

`make test-wasm` は SQLite WASM 用の拡張をビルドし、`examples/wasm` のテストを Chrome で実行します。Chrome はインストールしておきます。テストは、トークンを、`target/release` にビルドするネイティブの拡張のトークンと比べます。Linux と macOS で動き、[例](../guide/wasm.md#例の実行)と同じものが必要で、Node.js は 24 が必要です。

## CI

ワークフロー `regression.yml` は、すべてのプルリクエストと `main` への push で動きます。

| ジョブ | プラットフォーム | target |
| --- | --- | --- |
| Lint | Linux、x86_64 | `make check-format`、`make lint`、`make lint-features`、`make check-docs`、`make help` |
| Test | Linux、macOS、Windows の x86_64 と ARM64 | `make test`、`make e2e-release` |
| Test features | Linux、x86_64 | `make test-features` |
| Test Wasm | Linux、x86_64 | `make test-wasm` |

ワークフロー `periodic.yml` は、毎週日曜日に `make test` と `make e2e-release` を実行します。依存関係やランナーの新しい版で壊れたことを、リポジトリを変えなくても見つけられるようにするためです。
