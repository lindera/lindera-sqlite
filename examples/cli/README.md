# Search with a downloaded dictionary

This example tokenizes text and searches it with FTS5 in the SQLite CLI, with IPADIC downloaded from the [Lindera releases](https://github.com/lindera/lindera/releases). It needs the SQLite CLI, `sqlite3`, with FTS5 and the loading of extensions, and an extension built with `make build`, as [Build](https://lindera.github.io/lindera-sqlite/development/build.html) says. The SQLite CLI of macOS, `/usr/bin/sqlite3`, does not load extensions: [Check SQLite](https://lindera.github.io/lindera-sqlite/guide/installation.html#check-sqlite) says which one to use there. It was run with the SQLite CLI 3.46.1 of Ubuntu, and with 3.54.0 of Homebrew on macOS.

| File | Contents |
| --- | --- |
| [`lindera.yml`](lindera.yml) | The Lindera configuration file, which names the directory of the dictionary |
| [`search.sql`](search.sql) | Loads the extension, makes tables of FTS5 that read `lindera.yml`, tokenizes a text, and searches four documents |

## Run

From the root of the repository, download the dictionary into the directory of the example, and run `search.sql` there:

```sh
cd examples/cli
curl -fsSL -O https://github.com/lindera/lindera/releases/download/v7.4.3/lindera-ipadic-7.4.3.zip
unzip lindera-ipadic-7.4.3.zip
sqlite3 < search.sql
```

On macOS, run the last command with the SQLite CLI of Homebrew:

```sh
"$(brew --prefix sqlite)/bin/sqlite3" < search.sql
```

`sqlite3` without the name of a file opens a database in memory, which goes away when it ends.

It prints the tokens of `東京に行く`, and then the documents that have any of the words of the query `東京 OR 限定`, the best match first:

```text
surface
東京
に
行く
id|body|score
2|東京国際空港で限定のお土産を買った。|-1.80561555075594e-06
1|関西国際空港限定トートバッグを買った。|-1.12064343163539e-06
3|関西の空港から東京へ飛んだ。|-1.02200488997555e-06
```

The SQLite CLI 3.54.0 prints the same scores with 17 significant digits, `-1.8056155507559396e-06` for the first.

The extension has no function that tokenizes text, so `search.sql` indexes `東京に行く` in a table of its own, and reads its tokens back with [`fts5vocab`](https://www.sqlite.org/fts5.html#the_fts5vocab_virtual_table_module).

`bm25()` is lower for a better match. The scores are this small as `東京` and `限定` are each in two of the four documents, half of them, where the IDF of BM25 is not above 0, and FTS5 puts a very small number in its place; they still rank the documents. With a fifth document that has neither word, the same three come in the same order, from -0.59 to -0.34.

A query of two words without `OR` finds the documents that have both. The words of a query are tokenized by the tokenizer of the table, with the same configuration as the documents.

## Change it

- The extension is in another directory, or on another platform: change the path in `.load`. SQLite adds the extension of the file, `.so`, `.dylib` or `.dll`. On Windows, the file is `lindera_sqlite.dll`, without `lib`
- Another dictionary: download it from the same release, and change `dictionary:` in `lindera.yml` to its directory. [`resources/`](../../resources) has a configuration for each dictionary, with token filters made for its parts of speech
- Another working directory: write absolute paths in `.load`, in the argument `config` of the two tables and in `lindera.yml`. SQLite and the extension resolve relative ones against the working directory
