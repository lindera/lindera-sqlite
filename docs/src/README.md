# lindera-sqlite

[日本語](https://lindera.github.io/lindera-sqlite/ja/)

lindera-sqlite is a tokenizer of [FTS5](https://www.sqlite.org/fts5.html), the full-text search of SQLite, that tokenizes text with [Lindera](https://github.com/lindera/lindera), a morphological analyzer for Japanese, Korean, and Chinese. It is a loadable extension of SQLite, and adds one tokenizer to FTS5, `lindera_tokenizer`:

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

## What it is for

The tokenizers of FTS5 split text on spaces and punctuation, or into runs of three characters. Japanese and Chinese text has no spaces between words, and Korean text joins particles to words, so they do not find the words of these languages. With lindera-sqlite, FTS5 indexes the words that Lindera finds, and ranks the documents with `bm25()`. See [Full-Text Search with FTS5](guide/fts5.md).

The tokenizer can also index the [dependencies](guide/dependency_pairs.md) between the phrases of a Japanese sentence.

## What it runs on

| | Supported |
| --- | --- |
| SQLite | 3.20.0 or later, with FTS5 and the loading of extensions |
| Platforms | Linux, macOS, and Windows, each on x86_64 and on ARM64, and [SQLite WASM](guide/wasm.md) in a browser |
| Dictionaries | IPADIC, IPADIC NEologd, UniDic, JUMAN, and SudachiDict for Japanese, ko-dic for Korean, CC-CEDICT and Jieba for Chinese |

The extension of a release embeds no dictionary: you download the one you need, once.

## Where to go

| You want to | Read |
| --- | --- |
| Try the extension | [Quick Start](guide/quickstart.md) |
| Install the extension | [Installation](guide/installation.md) |
| Choose a dictionary, or filter the tokens | [Configuration](guide/configuration.md) |
| Make a table, and search it | [Full-Text Search with FTS5](guide/fts5.md) |
| Move to a new release | [Upgrade](guide/upgrade.md) |
| Rank the documents by the relations of their words | [Dependency Pairs](guide/dependency_pairs.md) |
| Have a dictionary inside the extension | [Embedded Dictionaries](guide/embedded_dictionaries.md) |
| Use the tokenizer in a program in Rust | [Rust Applications](guide/rust.md) |
| Use the tokenizer in a browser | [SQLite WASM](guide/wasm.md) |
| Know what an error means | [Troubleshooting](guide/troubleshooting.md) |
| Change the extension itself | [Build](development/build.md), the first page of the developer guide |

The [examples](https://github.com/lindera/lindera-sqlite/tree/main/examples) of the repository show the extension in the SQLite CLI, in Rust, in Python, in a web application, and in a browser.

## License

lindera-sqlite is released under the [MIT License](https://github.com/lindera/lindera-sqlite/blob/main/LICENSE). Each dictionary has a license of its own, which the file `NOTICE.txt` in its archive names.
