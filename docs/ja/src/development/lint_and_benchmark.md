# lint とベンチマーク

## lint

プルリクエストの前に、次を実行します。CI は警告が 1 つでもあると失敗します。

```sh
make format
make check-format
make lint
make lint-features
make check-docs
```

| target | 働き |
| --- | --- |
| `make format` | 4 つのパッケージ（ルート、`e2e`、`examples/rust`、`eval`）のコードを整形する |
| `make check-format` | 4 つのパッケージの整形を確かめる |
| `make lint` | すべての target に clippy を実行する。`make test` の feature を付けたルート、アプリケーションが組み込むときと同じく読み込める拡張のないルート、`e2e`、`examples/rust`、`eval` |
| `make lint-features` | `make test-features` の feature を付けたルートに clippy を実行する |
| `make check-docs` | 読み込める拡張のあるときとないときで、公開と非公開の項目のドキュメントコメントを rustdoc で確かめる |

`make check-docs` は、まず公開の項目だけをドキュメントにします。公開の項目のドキュメントが非公開の項目や、クレートのもう一方のモードの項目にリンクしていると、ここで失敗します。

ルート、`e2e`、`examples/rust`、`eval` はそれぞれ `Cargo.lock` を持ち、リポジトリで管理しています。リポジトリのほかのパッケージをパスで使わないルートと `examples/rust` の target は、cargo に `--locked` を付けます。`Cargo.lock` の版でビルドし、`Cargo.toml` が別の版を必要とすると、`Cargo.lock` を更新せずに止まります。

## スタイル

- コメント、メッセージ、コミット、Issue、プルリクエストは英語で書く
- モジュールと公開の項目にはドキュメントコメントを付ける
- テストとドキュメントの例の外では、`unwrap` と `expect` を使わない

## ベンチマーク

```sh
make bench
```

FTS5 がテキストごとに呼ぶ関数 `lindera_fts5_tokenize` を、`resources/lindera.yml` のトークナイザーで、4 種類の 60 KB のテキストに実行します。ラテン文字の小文字、大文字、ダイアクリティカルマーク付きのラテン文字、中国語の文字です。トークンは何もしないコールバックに渡すので、FTS5 の索引の費用は計測しません。

ベンチマークは `make test` の feature が組み込む IPADIC を使うので、辞書は要りません。
