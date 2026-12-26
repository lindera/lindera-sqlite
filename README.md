# lindera-sqlite

A tokenizer of [FTS5](https://www.sqlite.org/fts5.html), the full-text search of SQLite, that tokenizes text with [Lindera](https://github.com/lindera/lindera), a morphological analyzer for Japanese, Korean, and Chinese.

The tokenizers of FTS5 split text on spaces and punctuation, or into runs of three characters, which do not find the words of these languages. With lindera-sqlite, FTS5 indexes the words that Lindera finds. It is a loadable extension of SQLite, a crate that an application in Rust links into its own binary, and an extension of SQLite WASM in a browser.

## Documentation

- [English Documentation](https://lindera.github.io/lindera-sqlite/)
- [Japanese Documentation (日本語ドキュメント)](https://lindera.github.io/lindera-sqlite/ja/)

| For users | For developers |
| --- | --- |
| [Installation](https://lindera.github.io/lindera-sqlite/guide/installation.html) | [Build](https://lindera.github.io/lindera-sqlite/development/build.html) |
| [Quick Start](https://lindera.github.io/lindera-sqlite/guide/quickstart.html) | [Architecture](https://lindera.github.io/lindera-sqlite/development/architecture.html) |
| [Configuration](https://lindera.github.io/lindera-sqlite/guide/configuration.html) | [Testing](https://lindera.github.io/lindera-sqlite/development/testing.html) |
| [Full-Text Search with FTS5](https://lindera.github.io/lindera-sqlite/guide/fts5.html) | [Lint and Benchmark](https://lindera.github.io/lindera-sqlite/development/lint_and_benchmark.html) |
| [Upgrade](https://lindera.github.io/lindera-sqlite/guide/upgrade.html) | [Documentation](https://lindera.github.io/lindera-sqlite/development/documentation.html) |
| [Dependency Analysis](https://lindera.github.io/lindera-sqlite/guide/dependency.html) | [Release](https://lindera.github.io/lindera-sqlite/development/release.html) |
| [Dependency Pairs](https://lindera.github.io/lindera-sqlite/guide/dependency_pairs.html) | |
| [Troubleshooting](https://lindera.github.io/lindera-sqlite/guide/troubleshooting.html) | |

## Example

The extension needs SQLite 3.20.0 or later, with FTS5 and the loading of extensions, and a dictionary. On Linux on x86_64, download the extension, and IPADIC for Japanese:

```sh
curl -fsSL -O https://github.com/lindera/lindera-sqlite/releases/download/v7.4.3/lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip
unzip lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip
curl -fsSL -O https://github.com/lindera/lindera/releases/download/v7.4.3/lindera-ipadic-7.4.3.zip
unzip lindera-ipadic-7.4.3.zip
```

[Installation](https://lindera.github.io/lindera-sqlite/guide/installation.html) has the archives for the other platforms, and the SQLite to use on macOS. Name the dictionary in a file `lindera.yml`:

```yaml
segmenter:
  mode: "normal"
  dictionary: "lindera-ipadic"
```

Start the SQLite CLI in the same directory with `sqlite3`, load the extension, and search:

```sql
.load ./liblindera_sqlite lindera_fts5_tokenizer_init
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
INSERT INTO docs(body) VALUES
  ('東京国際空港で限定のお土産を買った。'),
  ('関西の空港から東京へ飛んだ。');
SELECT body FROM docs WHERE docs MATCH 'お土産';
```

```text
東京国際空港で限定のお土産を買った。
```

[Full-Text Search with FTS5](https://lindera.github.io/lindera-sqlite/guide/fts5.html) goes on from here. [`examples/cli`](examples/cli) has such a search as a file to run.

## Build

```sh
git clone https://github.com/lindera/lindera-sqlite.git
cd lindera-sqlite
make build
```

It needs Rust, Make, and Git, and writes the extension to `target/release`, as `liblindera_sqlite.so` on Linux. [Build](https://lindera.github.io/lindera-sqlite/development/build.html) has the details, and those of Windows. [Embedded Dictionaries](https://lindera.github.io/lindera-sqlite/guide/embedded_dictionaries.html) shows how to put a dictionary inside the extension.

## Search with dependency pairs

The token filter `japanese_dependency` of Lindera finds the dependencies between the phrases of a Japanese sentence, and the pairs of words that depend on each other can rank the documents of a search: see [Dependency Pairs](https://lindera.github.io/lindera-sqlite/guide/dependency_pairs.html), and [the examples](examples/README.md). The weights of the example are measured in [Measuring the Weights](https://lindera.github.io/lindera-sqlite/guide/measuring_weights.html).

## Rust applications

An application in Rust can link lindera-sqlite into its own binary, with the SQLite that rusqlite bundles and a dictionary: see [Rust Applications](https://lindera.github.io/lindera-sqlite/guide/rust.html).

## SQLite WASM

The extension also runs in a browser, in SQLite WASM, the official build of SQLite for WebAssembly. The package `lindera-sqlite-wasm` on npm has the extension and the script that loads it: see [SQLite WASM](https://lindera.github.io/lindera-sqlite/guide/wasm.html), and [`examples/wasm`](examples/wasm).

## License

MIT
