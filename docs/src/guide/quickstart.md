# Quick Start

This page goes from an empty directory to a full-text search of Japanese text, on Linux on x86_64. On another platform, take the archive of the extension from the table of [Installation](installation.md).

## Download the extension and a dictionary

```sh
mkdir lindera-quickstart
cd lindera-quickstart
curl -fsSL -O https://github.com/lindera/lindera-sqlite/releases/download/v7.4.3/lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip
unzip lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip
curl -fsSL -O https://github.com/lindera/lindera/releases/download/v7.4.3/lindera-ipadic-7.4.3.zip
unzip lindera-ipadic-7.4.3.zip
```

The directory now has the extension, `liblindera_sqlite.so`, and the dictionary IPADIC, in `lindera-ipadic`.

## Name the dictionary

Write a Lindera configuration file, `lindera.yml`, that names the directory of the dictionary:

```yaml
segmenter:
  mode: "normal"
  dictionary: "lindera-ipadic"
```

## Search

Start the SQLite CLI in the same directory, with `sqlite3`, and load the extension:

```sql
.load ./liblindera_sqlite lindera_fts5_tokenizer_init
.headers on
```

Make a table of FTS5 whose tokenizer is `lindera_tokenizer`, with the configuration file, and add four documents:

```sql
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
INSERT INTO docs(rowid, body) VALUES
  (1, '関西国際空港限定トートバッグを買った。'),
  (2, '東京国際空港で限定のお土産を買った。'),
  (3, '関西の空港から東京へ飛んだ。'),
  (4, '大阪で全文検索の実験をした。');
```

Search them, the best match first:

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '限定' ORDER BY bm25(docs);
```

```text
rowid|body
1|関西国際空港限定トートバッグを買った。
2|東京国際空港で限定のお土産を買った。
```

The words of a query are tokenized by the tokenizer of the table, so a query finds the words that the documents have. 空港 does not find the first document:

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '空港' ORDER BY bm25(docs);
```

```text
rowid|body
3|関西の空港から東京へ飛んだ。
2|東京国際空港で限定のお土産を買った。
```

## See the tokens

The extension has no function that tokenizes. To see the tokens of the documents, read them back from the index with [`fts5vocab`](https://www.sqlite.org/fts5.html#the_fts5vocab_virtual_table_module):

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

IPADIC has 関西国際空港 as one word, and the first document does not have 空港. [Configuration](configuration.md) shows how to split such words, and how to drop the particles and the punctuation.

`sqlite3` without the name of a file opens a database in memory, which goes away when it ends. With a file, such as `sqlite3 example.db`, the table stays, and every later connection has to load the extension, from a working directory where `lindera.yml` and `lindera-ipadic` are found, to use it.

## Next

- [Configuration](configuration.md): other dictionaries, filters, and words of your own
- [Full-Text Search with FTS5](fts5.md): the queries, the ranking, and the arguments of the tokenizer
- [`examples/cli`](https://github.com/lindera/lindera-sqlite/tree/main/examples/cli) has such a search as a file to run, with an extension built from the source, and with filters that convert numbers and ignore the case
