# リリース

lindera-sqlite の版は、ビルドに使う Lindera の版と同じです。lindera-sqlite 7.4.3 は Lindera 7.4.3 でビルドしています。Lindera のリリースの後にリリースします。

## 版の変更

プルリクエストで、次のファイルの Lindera とクレートの版を変えます。

| ファイル | 版を持つもの |
| --- | --- |
| `Cargo.toml` | クレートの版と、依存関係 `lindera` の版 |
| `Cargo.lock` | Lindera のクレートの版。`cargo update` で変える |
| `Makefile` | `make dictionary` がダウンロードする Lindera のリリースの `LINDERA_VERSION` |
| `e2e/Cargo.toml`、`examples/rust/Cargo.toml` | 依存関係 `lindera` の版と、それぞれの `Cargo.lock`、`eval` の `Cargo.lock` |
| `examples/python/requirements.txt` | Python のパッケージ `lindera` の版 |
| `examples/wasm/package.json` | 例の版と、その `package-lock.json` |
| `src/lib.rs` | クレートのドキュメントの中の `Cargo.toml` の例の版 |
| このドキュメントのページ、`README.md`、例の README | リリースのアーカイブの URL と、`make dictionary` のパス |

古い版で `grep -rn` すると見つかります。[重みの計測](../guide/measuring_weights.md)と例の数値は Lindera の解析から作るので、新しい版で変わったら計測し直し、表と出力を変えます。

## リリースの作成

プルリクエストがマージされたら、`main` でタグを作ります。

```sh
git switch main
git pull
make tag
```

`make tag` は、クレートの版を読み、`v7.4.3` のようなタグ `v<version>` を作って push します。タグでワークフロー `release.yml` が始まります。

| ジョブ | 働き |
| --- | --- |
| Build | Linux、macOS、Windows の x86_64 と ARM64 で、`make test` と `make e2e-release` を実行し、テストで読み込んだ、辞書を組み込まない拡張をアーカイブにする |
| Build Wasm | `make test-wasm` を実行し、SQLite WASM 用のアーカイブとパッケージ `lindera-sqlite-wasm` を作る |
| Publish release | 7 つのアーカイブをタグのリリースにアップロードし、公開して最新にする。前にタグのために作った下書きは、そのノートを残す。公開済みのリリースは変えない |
| Publish crate | crates.io にその版がなければ、クレートを crates.io に公開する |
| Publish npm | npm にその版がなければ、`lindera-sqlite-wasm` を npm に公開する |

公開するジョブは両方のビルドの後に動くので、テストが失敗すると何も公開しません。ブランチで手動で実行すると、アーカイブをビルドしてテストし、何も公開しません。

## secret

| 公開先 | 必要なもの |
| --- | --- |
| crates.io | リポジトリの secret `CRATES_TOKEN` |
| npm | token は不要。npm は、パッケージの trusted publisher としてジョブの ID トークンを受け取る。npmjs.com のパッケージの設定で、このリポジトリと `release.yml` を指定しておく（Issue [#124](https://github.com/lindera/lindera-sqlite/issues/124)） |

## リリースの後

- リリースの 7 つのアーカイブとノートを確かめる
- [クイックスタート](../guide/quickstart.md)と同じく、1 つのプラットフォームのアーカイブが読み込めることを確かめる
- [crates.io](https://crates.io/crates/lindera-sqlite) と [npm](https://www.npmjs.com/package/lindera-sqlite-wasm) の版を確かめる
