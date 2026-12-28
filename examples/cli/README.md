# Search with a downloaded dictionary

This example tokenizes text and searches it with FTS5 in the SQLite CLI, with IPADIC downloaded from the [Lindera releases](https://github.com/lindera/lindera/releases). It needs the SQLite CLI, `sqlite3`, with FTS5 and the loading of extensions, and an extension built with `make build`, as [Build](https://lindera.github.io/lindera-sqlite/development/build.html) says. The SQLite CLI of macOS, `/usr/bin/sqlite3`, does not load extensions: [Check SQLite](https://lindera.github.io/lindera-sqlite/guide/installation.html#check-sqlite) says which one to use there. It was run on Linux, with the SQLite CLI 3.46.1 of Ubuntu and with 3.54.0.

| File | Contents |
| --- | --- |
| [`lindera.yml`](lindera.yml) | The Lindera configuration file, which names the directory of the dictionary, with the filters of [`resources/lindera.yml`](../../resources/lindera.yml) |
| [`search.sql`](search.sql) | Loads the extension, makes tables of FTS5 that read `lindera.yml`, tokenizes a text, and searches the documents of [`documents.tsv`](../../resources/shared/documents.tsv) |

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

It prints the tokens of `鉛筆を三十五本買った。`, and then the documents that each of three queries finds, the best match first:

```text
surface
鉛筆
35
本
買っ
query|id|body|score
東京 OR 限定|2|東京国際空港で限定のお土産を買った。|-1.96438982413144
東京 OR 限定|1|関西国際空港限定トートバッグを買った。|-1.29620125101461
東京 OR 限定|3|関西の空港から東京へ飛んだ。|-1.29620125101461
35本|5|鉛筆を三十五本買った。|-1.29620125101461
35本|6|鉛筆を35本買った。|-1.29620125101461
lindera|7|Linderaを使う。|-2.4011093768097
```

The SQLite CLI 3.54.0 prints the scores with 17 significant digits.

The filters of `lindera.yml` write the numbers in Arabic numerals and lower the case, so `35本` finds `三十五本`, and `lindera` finds `Lindera`. [Convert numbers](https://lindera.github.io/lindera-sqlite/guide/configuration.html#convert-numbers) and [Ignore case and symbols](https://lindera.github.io/lindera-sqlite/guide/configuration.html#ignore-case-and-symbols) say what they do, and where their limits are.

The extension has no function that tokenizes text, so `search.sql` indexes `鉛筆を三十五本買った。` in a table of its own, and reads its tokens back with [`fts5vocab`](https://www.sqlite.org/fts5.html#the_fts5vocab_virtual_table_module).

`bm25()` is lower for a better match. `東京 OR 限定` finds the documents that have either of the two words, and a query of two words without `OR` those that have both. The words of a query are tokenized by the tokenizer of the table, with the same configuration as the documents.

[lindera-duckdb](https://github.com/lindera/lindera-duckdb) and [lindera-tantivy](https://github.com/lindera/lindera-tantivy) test the same configuration with the same documents.

## Change it

- The extension is in another directory, or on another platform: change the path in `.load`. SQLite adds the extension of the file, `.so`, `.dylib` or `.dll`. On Windows, the file is `lindera_sqlite.dll`, without `lib`
- Another dictionary: download it from the same release, and change `dictionary:` in `lindera.yml` to its directory. The token filters are made for the parts of speech of IPADIC: take those of the configuration of that dictionary in [`resources/`](../../resources)
- Another working directory: write absolute paths in `.load`, in `.import`, in the argument `config` of the two tables and in `lindera.yml`. SQLite and the extension resolve relative ones against the working directory
