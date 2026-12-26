# Build

## Tools

| Tool | For |
| --- | --- |
| Rust, stable, with Cargo | Everything |
| Make | The targets below |
| Git | The source |
| Python 3 | `make dictionary`, which the end-to-end tests need, unpacks the archives of Lindera with it |
| curl | `make dictionary` downloads with it |
| Emscripten 6.0.9, `jq`, and the target `wasm32-unknown-emscripten` of Rust | `make wasm`, see [SQLite WASM](../guide/wasm.md#run-the-example) |

On Windows, run Make in Git Bash: the recipes are commands of a POSIX shell, as the workflows run them.

`make` with no target lists the targets, which `make help` also does.

## Build the extension

```sh
git clone https://github.com/lindera/lindera-sqlite.git
cd lindera-sqlite
make build
```

`make build` builds the extension in release mode, as a release does, and writes it to `target/release`:

| Platform | File |
| --- | --- |
| Linux | `target/release/liblindera_sqlite.so` |
| macOS | `target/release/liblindera_sqlite.dylib` |
| Windows | `target/release/lindera_sqlite.dll` |

It runs `make release`, which is `cargo rustc --release --lib --crate-type cdylib`: with the other crate type of `Cargo.toml`, `rlib`, in the same call of rustc, as `cargo build --release` has it, Cargo leaves out the link-time optimization of the release profile, without a warning.

`make debug` builds the extension in debug mode, in `target/debug`, which takes less time to build.

## Features

`FEATURES` builds the extension with features on top of the default ones, such as a dictionary inside ([Embedded Dictionaries](../guide/embedded_dictionaries.md)) or a model of dependencies ([Dependency Analysis](../guide/dependency.md#features)). Commas separate several features:

```sh
make build FEATURES=embed-ipadic,embed-dependency-ipadic
```

| Feature | What it does |
| --- | --- |
| `extension`, on by default | The loadable extension: the entry point `lindera_fts5_tokenizer_init`, which calls SQLite through the table of routines that SQLite gives it. Without it, the crate links into an application that links SQLite ([Rust Applications](../guide/rust.md)) |
| `dependency`, on by default | The token filter `japanese_dependency`, with its model from a file |
| `embed-*` | A dictionary or a model inside the extension |

## The files that a build writes

| Directory | What is in it | Removed by |
| --- | --- | --- |
| `target/` | The builds of the crate | `make clean` |
| `e2e/target/`, `examples/rust/target/`, `eval/target/` | The builds of the other packages | `make clean` |
| `target/wasm/` | The package `lindera-sqlite-wasm` of `make wasm` | `make clean` |
| `.tmp/` | The dictionary and the model of `make dictionary`, and their configurations | `make clean-all` |
| `.venv/` | The Python of the examples, of `make configure` | `make clean-all` |

The root, `e2e`, `examples/rust`, and `eval` are four packages, each with a `Cargo.lock` and a `target` directory of its own, and not one workspace. In one build, Cargo would unify the features of libsqlite3-sys, and rusqlite, which `e2e` and `examples/rust` use, does not compile with the feature `loadable_extension` that the feature `extension` of the root turns on. `eval` is apart so that its dependency on parquet does not reach the builds of the others.
