# Lint and Benchmark

## Lint

Run these before a pull request. The CI fails on any warning:

```sh
make format
make check-format
make lint
make lint-features
make check-docs
```

| Target | What it does |
| --- | --- |
| `make format` | Formats the code of the four packages: the root, `e2e`, `examples/rust`, and `eval` |
| `make check-format` | Checks the format of the four packages |
| `make lint` | Runs clippy on all targets: on the root with the features of `make test`, on the root without the loadable extension, as an application links it, and on `e2e`, `examples/rust`, and `eval` |
| `make lint-features` | Runs clippy on the root with the features of `make test-features` |
| `make check-docs` | Checks the documentation comments with rustdoc, with and without the loadable extension, for the public and for the private items |

`make check-docs` documents the public items alone first, which fails on a public item whose documentation links to a private one, or to an item of the other mode of the crate.

The root, `e2e`, `examples/rust`, and `eval` each have a `Cargo.lock`, which the repository tracks. The targets of the root and of `examples/rust`, which use no other package of the repository by path, run cargo with `--locked`: they build with the versions in `Cargo.lock`, and stop, rather than update it, when `Cargo.toml` needs other versions.

## Style

- The comments, the messages, the commits, the issues, and the pull requests are in English
- A module and a public item have a documentation comment
- No `unwrap` or `expect` outside the tests and the examples of the documentation

## Benchmark

```sh
make bench
```

It runs `lindera_fts5_tokenize`, the function that FTS5 calls for each text, with the tokenizer of `resources/lindera.yml`, on 60 KB of text of four kinds: lowercase Latin letters, uppercase ones, Latin letters with diacritics, and Chinese characters. The tokens go to a callback that does nothing, so the cost of the index of FTS5 is not measured.

The benchmark uses the IPADIC that the features of `make test` embed, so it needs no dictionary.
