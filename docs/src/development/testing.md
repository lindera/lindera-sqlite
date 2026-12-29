# Testing

## The targets

| Target | What it runs |
| --- | --- |
| `make test` | The unit tests of the crate, with the dictionaries of `embed-cjk`, and those of the library of the examples in Rust, which reads their documents and queries |
| `make e2e` | Builds the extension in debug mode, and runs the end-to-end tests on it, then the tests of the tokenizer linked into the process |
| `make e2e-release` | The same, with the extension built in release mode |
| `make test_debug`, `make test_release` | The end-to-end tests on the extension that the last build left in `target/debug` or in `target/release`, without building it |
| `make test-features` | The tests that need the features of the dictionaries and of the dependency filter, and the checks of the outputs that the documentation shows |
| `make test-wasm` | Builds the extension for SQLite WASM, and tests it and its example in Chrome |

## The end-to-end tests

The package `e2e` loads the built extension into the SQLite of rusqlite, and indexes and searches with it. `make e2e` builds the extension in `target/debug`, and runs `make test_debug` on it, with IPADIC and the model of the dependency filter for it, which `make dictionary` downloads from the release of Lindera into `.tmp`. The tests read the dictionary from its files, so the extension can have any `FEATURES`.

It then links lindera-sqlite into the process of the tests, registers the tokenizer, which the tests make in code, and indexes and searches with it, without `LINDERA_CONFIG_FILE` ([Rust Applications](../guide/rust.md)).

| Test of `e2e/tests` | What it checks |
| --- | --- |
| `load_extension.rs` | The extension loads, and tables of it index, search, and mark the matches, with the configurations of `make dictionary`; the queries of [the shared files](#the-files-shared-with-lindera-duckdb-and-lindera-tantivy) find their documents |
| `missing_configuration.rs` | A table without a configuration fails with `error in tokenizer constructor` |
| `in_process.rs` | `register_tokenizer`, with the feature `in-process` |
| `in_process_auto_extension.rs` | `register_auto_extension`, with the feature `in-process` |
| `dependency_pair_indexes.rs` | The statements, the query and the output of [Index the pairs](../guide/dependency_pairs.md#index-the-pairs), with the feature `dependency-pair-indexes` |

## The files shared with lindera-duckdb and lindera-tantivy

lindera-sqlite, [lindera-duckdb](https://github.com/lindera/lindera-duckdb) and [lindera-tantivy](https://github.com/lindera/lindera-tantivy) have the same configuration for IPADIC, and test it with the same texts, documents and queries. A result that differs between two of them comes from the engines, or is a bug.

| File | Contents |
| --- | --- |
| `resources/lindera.yml` | The configuration |
| `resources/shared/tokens.tsv` | Texts, and the tokens of each |
| `resources/shared/documents.tsv` | Documents to search |
| `resources/shared/queries.tsv` | Queries, and the documents that have all of the words of each |

The unit test of `resources/lindera.yml` reads `tokens.tsv`, and `load_extension.rs` reads the documents and the queries. A search that is particular to FTS5, such as one with `query any`, has a test of its own there. `examples/cli/lindera.yml` has the same filters, with the dictionary in a directory: change them in both files, or a test of `load_extension.rs` fails.

Change these files in the three repositories, so that they stay the same, byte for byte. This compares one with that of lindera-duckdb, and prints nothing when they are the same:

```sh
curl -fsSL https://raw.githubusercontent.com/lindera/lindera-duckdb/main/resources/shared/tokens.tsv | cmp - resources/shared/tokens.tsv
```

`examples/documents.tsv` and `examples/queries.tsv` are other files, those of the examples of the dependency pairs.

## The outputs in the documentation

`make test-features` also builds the extension with the features of its tests, in `target/debug`, and checks the outputs that the documentation shows against those of that build:

- It runs the example of [Search with dependency pairs](https://github.com/lindera/lindera-sqlite/blob/main/examples/rust/README.md) with IPADIC, and compares its output with the one that `examples/rust/README.md` shows, between the markers `<!-- the output of dependency_pairs -->` and `<!-- end of the output of dependency_pairs -->`.
- The test `dependency_pair_indexes` runs the statements and the query of [Index the pairs](../guide/dependency_pairs.md#index-the-pairs), as they are written on the page, and compares the output with the one there. It reads them from `docs/src/guide/dependency_pairs.md`, between the markers `<!-- the statements of dependency_pair_indexes -->` and the others, and checks that `docs/ja/src/guide/dependency_pairs.md` has the same blocks.
- Last, it runs the tests of `eval`, the program of [Measuring the Weights](../guide/measuring_weights.md). One of them computes the features of the documents of the example for its first query, and checks them against the outputs of the example and of the page.

A change of the example or of the statements has to change the outputs on the pages too.

## SQLite WASM

`make test-wasm` builds the extension for SQLite WASM, and runs the tests of `examples/wasm` in Chrome, which has to be installed. They compare the tokens with those of the native extension, which it builds in `target/release`. It runs on Linux and macOS, and needs what [the example](../guide/wasm.md#run-the-example) does, but Node.js 24.

## CI

The workflow `regression.yml` runs on every pull request and every push to `main`:

| Job | Platforms | Targets |
| --- | --- | --- |
| Lint | Linux, x86_64 | `make check-format`, `make lint`, `make lint-features`, `make check-docs`, `make help` |
| Test | Linux, macOS, and Windows, each on x86_64 and on ARM64 | `make test`, `make e2e-release` |
| Test features | Linux, x86_64 | `make test-features` |
| Test Wasm | Linux, x86_64 | `make test-wasm` |

The workflow `periodic.yml` runs `make test` and `make e2e-release` every Sunday, so that a new version of a dependency or of a runner that breaks them is found without a change of the repository.
