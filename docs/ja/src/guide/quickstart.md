# クイックスタート

このページでは、x86_64 の Linux で、空のディレクトリから日本語のテキストの全文検索までを行います。ほかのプラットフォームでは、[インストール](installation.md)の表から拡張のアーカイブを選びます。

## 拡張と辞書のダウンロード

```sh
mkdir lindera-quickstart
cd lindera-quickstart
curl -fsSL -O https://github.com/lindera/lindera-sqlite/releases/download/v7.5.0/lindera-sqlite-x86_64-unknown-linux-gnu-v7.5.0.zip
unzip lindera-sqlite-x86_64-unknown-linux-gnu-v7.5.0.zip
curl -fsSL -O https://github.com/lindera/lindera/releases/download/v7.5.0/lindera-ipadic-7.5.0.zip
unzip lindera-ipadic-7.5.0.zip
```

ディレクトリに、拡張 `liblindera_sqlite.so` と、辞書 IPADIC のディレクトリ `lindera-ipadic` ができます。

## 辞書の指定

辞書のディレクトリを指定した Lindera の設定ファイル `lindera.yml` を書きます。

```yaml
segmenter:
  mode: "normal"
  dictionary: "lindera-ipadic"
```

## 検索

同じディレクトリで `sqlite3` を実行して SQLite CLI を起動し、拡張を読み込みます。

```sql
.load ./liblindera_sqlite lindera_fts5_tokenizer_init
.headers on
```

トークナイザーが `lindera_tokenizer` で、設定ファイルを指定した FTS5 の表を作り、文書を 4 つ入れます。

```sql
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
INSERT INTO docs(rowid, body) VALUES
  (1, '関西国際空港限定トートバッグを買った。'),
  (2, '東京国際空港で限定のお土産を買った。'),
  (3, '関西の空港から東京へ飛んだ。'),
  (4, '大阪で全文検索の実験をした。');
```

よく一致するものから順に検索します。

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '限定' ORDER BY bm25(docs);
```

```text
rowid|body
1|関西国際空港限定トートバッグを買った。
2|東京国際空港で限定のお土産を買った。
```

クエリの語も表のトークナイザーで分かち書きされるので、クエリが見つけるのは文書にある単語です。「空港」では 1 つ目の文書は見つかりません。

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '空港' ORDER BY bm25(docs);
```

```text
rowid|body
3|関西の空港から東京へ飛んだ。
2|東京国際空港で限定のお土産を買った。
```

## トークンの確認

拡張には分かち書きをする関数がありません。文書のトークンは、[`fts5vocab`](https://www.sqlite.org/fts5.html#the_fts5vocab_virtual_table_module) で索引から読み出して確かめます。

```sql
CREATE VIRTUAL TABLE docs_tokens USING fts5vocab(docs, instance);
SELECT doc, group_concat(term, ' ') AS tokens
FROM (SELECT doc, term FROM docs_tokens ORDER BY doc, offset)
GROUP BY doc;
```

```text
doc|tokens
1|関西国際空港 限定 トートバッグ を 買っ た 。
2|東京 国際 空港 で 限定 の お 土産 を 買っ た 。
3|関西 の 空港 から 東京 へ 飛ん だ 。
4|大阪 で 全文 検索 の 実験 を し た 。
```

IPADIC では「関西国際空港」が 1 つの単語なので、1 つ目の文書には「空港」がありません。こうした単語を分ける方法と、助詞や句読点を除く方法は[設定](configuration.md)にあります。

ファイル名を付けずに起動した `sqlite3` は、メモリーの中のデータベースを開き、終了すると消えます。`sqlite3 example.db` のようにファイルを開くと表が残ります。その表を使う後の接続は、どれも `lindera.yml` と `lindera-ipadic` が見つかる作業ディレクトリで拡張を読み込みます。

## 次に読むページ

- [設定](configuration.md): ほかの辞書、フィルター、独自の単語
- [FTS5 での全文検索](fts5.md): クエリ、順位付け、トークナイザーの引数
- [`examples/cli`](https://github.com/lindera/lindera-sqlite/tree/main/examples/cli) には、同じような検索を、ソースからビルドした拡張で実行するファイルがあります。数を変換し、大文字と小文字を区別しないフィルターを使います
