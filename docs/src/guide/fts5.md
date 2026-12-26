# Full-Text Search with FTS5

The extension adds a tokenizer to [FTS5](https://www.sqlite.org/fts5.html), the full-text search of SQLite. Everything else is FTS5: the tables, the queries, and the ranking. This page shows what the tokenizer changes. The examples load the extension, and use the configuration file of [Quick Start](quickstart.md).

## Make a table

The option `tokenize` of a table of FTS5 names the tokenizer, followed by its arguments:

```sql
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
```

| Argument | What it does |
| --- | --- |
| `config <path>` | The configuration file of the table. A relative path is read from the working directory of the process. Without it, the file that `LINDERA_CONFIG_FILE` names. See [Configuration](configuration.md#name-the-configuration-file) |
| `query any` | A string of a query finds the documents with any of its tokens, in place of the phrase of them. See [Any of the tokens](#any-of-the-tokens) |

The value of `tokenize` is kept in the schema of the database, so a table is tokenized with the same arguments whenever it is opened. A wrong argument, or a configuration that does not load, fails `CREATE VIRTUAL TABLE` with `error in tokenizer constructor`, and the cause goes to the standard error of the process: see [Troubleshooting](troubleshooting.md).

Every column of the table is tokenized with the same tokenizer. A table with another configuration is another table.

## Add documents

```sql
INSERT INTO docs(rowid, body) VALUES
  (1, '関西国際空港限定トートバッグを買った。'),
  (2, '東京国際空港で限定のお土産を買った。'),
  (3, '関西の空港から東京へ飛んだ。'),
  (4, '大阪で全文検索の実験をした。');
```

A table can also index the rows of another table, with the options `content` and `content_rowid` and triggers that keep the index in step: see [External Content Tables](https://www.sqlite.org/fts5.html#external_content_tables) in the documentation of SQLite, and [Dependency Pairs](dependency_pairs.md#index-the-pairs) for an example with three tables of FTS5 on the same text.

## Search

`MATCH` takes a query of FTS5. Its strings are tokenized by the tokenizer of the table, with the same configuration as the documents.

A string whose tokens are several words finds them as a phrase, one after another:

```sql
.headers on
SELECT rowid, body FROM docs WHERE docs MATCH '国際空港';
```

```text
rowid|body
2|東京国際空港で限定のお土産を買った。
```

国際空港 is the tokens 国際 and 空港, which the second document has in this order. The first document has 関西国際空港 as one token, and is not found.

Strings separated by spaces have to be all in a document, and `OR` finds any of them:

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '東京 空港' ORDER BY rank;
```

```text
rowid|body
3|関西の空港から東京へ飛んだ。
2|東京国際空港で限定のお土産を買った。
```

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '東京 OR 限定' ORDER BY rank;
```

```text
rowid|body
2|東京国際空港で限定のお土産を買った。
1|関西国際空港限定トートバッグを買った。
3|関西の空港から東京へ飛んだ。
```

A string followed by `*` finds the tokens that begin with it:

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '関西*' ORDER BY rank;
```

```text
rowid|body
1|関西国際空港限定トートバッグを買った。
3|関西の空港から東京へ飛んだ。
```

The [syntax of a query](https://www.sqlite.org/fts5.html#full_text_query_syntax) of FTS5 has the rest: columns, `NEAR`, `NOT`, and the quoting of strings.

## Rank the results

`ORDER BY rank` puts the best match first. `rank` is `bm25()` by default, which is lower for a better match:

```sql
SELECT rowid, bm25(docs) AS score FROM docs WHERE docs MATCH '空港' ORDER BY score;
```

```text
rowid|score
3|-1.02200488997555e-06
2|-9.0280777537797e-07
```

The scores are this small because 空港 is in two of the four documents, half of them, where the IDF of BM25 is not above 0, and FTS5 puts a very small number in its place. They still rank the documents. In a larger table, where a word is in fewer of the documents, the scores are larger.

## Highlight the matches

The tokenizer gives FTS5 the position of each token in the text, so `highlight()` and `snippet()` mark the words that match:

```sql
SELECT rowid, highlight(docs, 0, '[', ']') AS body FROM docs WHERE docs MATCH '空港' ORDER BY rank;
```

```text
rowid|body
3|関西の[空港]から東京へ飛んだ。
2|東京国際[空港]で限定のお土産を買った。
```

## See the tokens

The extension has no function that tokenizes. A table of [`fts5vocab`](https://www.sqlite.org/fts5.html#the_fts5vocab_virtual_table_module) reads the tokens back from the index:

```sql
CREATE VIRTUAL TABLE docs_tokens USING fts5vocab(docs, instance);
SELECT group_concat(term, ' ') AS tokens
FROM (SELECT term FROM docs_tokens WHERE doc = 3 ORDER BY offset);
```

```text
tokens
関西 の 空港 から 東京 へ 飛ん だ 。
```

To see the tokens of a text, insert it into a table of the same configuration, and read them back in the same way.

## Any of the tokens

With `query any`, a string of a query finds the documents with any of its tokens: the tokenizer gives FTS5 the tokens of a string at one position, as synonyms of one another. It is meant for a string that is a sentence, such as a question:

```sql
CREATE VIRTUAL TABLE docs_any USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml' query any");
INSERT INTO docs_any(rowid, body) SELECT rowid, body FROM docs;
SELECT rowid, body FROM docs_any WHERE docs_any MATCH '東京の空港' ORDER BY rank;
```

```text
rowid|body
3|関西の空港から東京へ飛んだ。
2|東京国際空港で限定のお土産を買った。
4|大阪で全文検索の実験をした。
```

Without `query any`, 東京の空港 is a phrase, which no document has. With it, the fourth document is found by の: a configuration that drops the particles, as those of [Configuration](configuration.md#filter-the-tokens) do, keeps such words out of a query.

For the IDF of the string, FTS5 counts the documents with any of its tokens, and a document scores by how many of them it has, whichever they are. An `OR` of the words, written by the application, scores each word with an IDF of its own. [Dependency Pairs](dependency_pairs.md#index-the-pairs) uses `query any` on tables whose tokens are pairs of words.

`query any` changes the queries only: the documents are indexed as without it.
