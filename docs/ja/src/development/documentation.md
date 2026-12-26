# ドキュメント

このドキュメントは [mdBook](https://rust-lang.github.io/mdBook/) で作っています。同じページを持つ 2 冊の本です。

| 言語 | ソース | 公開先 |
| --- | --- | --- |
| 英語 | `docs/src` | <https://lindera.github.io/lindera-sqlite/> |
| 日本語 | `docs/ja/src` | <https://lindera.github.io/lindera-sqlite/ja/> |

## 変更の確認

CI と同じ版の mdBook 0.5.4 を、[リリース](https://github.com/rust-lang/mdBook/releases/tag/v0.5.4)か Cargo でインストールします。

```sh
cargo install mdbook --version 0.5.4 --locked
```

本をブラウザーで開きます。ファイルを変えると、ページも変わります。

```sh
mdbook serve docs --open
mdbook serve docs/ja --open
```

## 規則

- 両方の言語を同じプルリクエストで変える。ファイルの名前は同じにし、見出しの順も同じにする
- 新しいページには、両方の `SUMMARY.md` に行を足す
- 説明は 1 か所に書く。`README.md` と例の README は、ここのページにリンクし、説明を繰り返さない。Lindera がすることは、[Lindera のドキュメント](https://lindera.github.io/lindera/ja/)にリンクする
- コマンドとクエリは実行し、その出力を貼る。出力は端末での SQLite CLI の表示を写し、エラーのメッセージも CLI が表示したとおりに写す
- mdBook は、ほかのページと見出しへのリンクを確かめない。ブラウザーでたどって確かめる

## テストが読むブロック

[ペアの索引](../guide/dependency_pairs.md#ペアの索引)には、目印 `<!-- the statements of dependency_pair_indexes -->`、`<!-- the query of dependency_pair_indexes -->`、`<!-- the output of dependency_pair_indexes -->` から、それぞれの `<!-- end of ... -->` までの間に、3 つのコードブロックがあります。`make test-features` のテスト `dependency_pair_indexes` は、文とクエリを実行し、出力をブロックと比べます。日本語のページも同じ目印と同じブロックを持ち、テストはそれも確かめます。両方を変え、目印は残します（[テスト](testing.md#ドキュメントの出力)）。

## 公開

ワークフロー `deploy-docs.yml` は、`docs/` を変えるプルリクエストで 2 冊をビルドし、何も公開しません。プルリクエストがマージされると、`main` からもう一度ビルドして GitHub Pages に公開します。

公開には、リポジトリの設定の「Pages」で、ソースを「GitHub Actions」にしておく必要があります。

mdBook の検索は日本語の単語を見つけないので、日本語の本では検索を無効にしています。
