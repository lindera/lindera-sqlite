# lindera-sqlite

[English](https://lindera.github.io/lindera-sqlite/)

lindera-sqlite は、日本語、韓国語、中国語の形態素解析器 [Lindera](https://github.com/lindera/lindera) でテキストを分かち書きする、SQLite の全文検索 [FTS5](https://www.sqlite.org/fts5.html) のトークナイザーです。SQLite の拡張として読み込み、FTS5 にトークナイザー `lindera_tokenizer` を 1 つ追加します。

```sql
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
INSERT INTO docs(body) VALUES
  ('東京国際空港で限定のお土産を買った。'),
  ('関西の空港から東京へ飛んだ。');
SELECT body FROM docs WHERE docs MATCH 'お土産';
```

```text
東京国際空港で限定のお土産を買った。
```

## 用途

FTS5 のトークナイザーは、テキストを空白と記号で区切るか、3 文字ずつに区切ります。日本語と中国語は単語の間に空白がなく、韓国語は助詞が単語に付くため、これらの言語の単語を見つけられません。lindera-sqlite を使うと、FTS5 は Lindera が見つけた単語を索引に入れ、`bm25()` で文書に順位を付けます。手順は [FTS5 での全文検索](guide/fts5.md)にあります。

日本語の文の文節の間の[係り受け](guide/dependency_pairs.md)も索引に入れられます。

## 動作環境

| | 対応 |
| --- | --- |
| SQLite | 3.20.0 以降。FTS5 と拡張の読み込みが有効なもの |
| プラットフォーム | Linux、macOS、Windows の x86_64 と ARM64、ブラウザーの [SQLite WASM](guide/wasm.md) |
| 辞書 | 日本語の IPADIC、IPADIC NEologd、UniDic、JUMAN、SudachiDict、韓国語の ko-dic、中国語の CC-CEDICT と Jieba |

リリースの拡張は辞書を組み込んでいません。使う辞書を一度ダウンロードします。

## 読むページ

| したいこと | ページ |
| --- | --- |
| 拡張を試す | [クイックスタート](guide/quickstart.md) |
| 拡張をインストールする | [インストール](guide/installation.md) |
| 辞書を選ぶ、トークンを絞る | [設定](guide/configuration.md) |
| 表を作って検索する | [FTS5 での全文検索](guide/fts5.md) |
| 新しいリリースに移る | [アップグレード](guide/upgrade.md) |
| 単語の関係で文書を並べ替える | [係り受けのペア](guide/dependency_pairs.md) |
| 辞書を拡張に組み込む | [辞書の組み込み](guide/embedded_dictionaries.md) |
| Rust のプログラムでトークナイザーを使う | [Rust のアプリケーション](guide/rust.md) |
| ブラウザーでトークナイザーを使う | [SQLite WASM](guide/wasm.md) |
| エラーの意味を知る | [トラブルシューティング](guide/troubleshooting.md) |
| 拡張そのものを変える | 開発者ガイドの最初のページ、[ビルド](development/build.md) |

リポジトリの[例](https://github.com/lindera/lindera-sqlite/tree/main/examples)には、SQLite CLI、Rust、Python、Web アプリケーション、ブラウザーで拡張を使う例があります。

## ライセンス

lindera-sqlite は [MIT License](https://github.com/lindera/lindera-sqlite/blob/main/LICENSE) で公開しています。辞書にはそれぞれのライセンスがあり、アーカイブの中のファイル `NOTICE.txt` に書いてあります。
