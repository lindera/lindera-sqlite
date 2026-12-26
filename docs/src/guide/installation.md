# Installation

The extension is one shared library. Download it from a release, and load it into SQLite.

## Check SQLite

The extension needs SQLite 3.20.0 or later, built with FTS5 and with the loading of extensions. In the SQLite CLI:

```sql
SELECT sqlite_version(), sqlite_compileoption_used('ENABLE_FTS5');
```

```text
3.46.1|1
```

The second column is 1 when FTS5 is built in. The extension refuses to load into an SQLite older than 3.20.0: it reaches FTS5 with `sqlite3_bind_pointer`, which SQLite 3.20.0 added.

The SQLite CLI of macOS, `/usr/bin/sqlite3`, is built without the loading of extensions. Install the one of Homebrew, which Homebrew does not put on the `PATH`, and start it with its full path:

```sh
brew install sqlite
"$(brew --prefix sqlite)/bin/sqlite3"
```

## Download the extension

Each [release](https://github.com/lindera/lindera-sqlite/releases) has one archive for each platform:

| Platform | Archive | File |
| --- | --- | --- |
| Linux, x86_64 | `lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip` | `liblindera_sqlite.so` |
| Linux, ARM64 | `lindera-sqlite-aarch64-unknown-linux-gnu-v7.4.3.zip` | `liblindera_sqlite.so` |
| macOS, Intel | `lindera-sqlite-x86_64-apple-darwin-v7.4.3.zip` | `liblindera_sqlite.dylib` |
| macOS, Apple silicon | `lindera-sqlite-aarch64-apple-darwin-v7.4.3.zip` | `liblindera_sqlite.dylib` |
| Windows, x86_64 | `lindera-sqlite-x86_64-pc-windows-msvc-v7.4.3.zip` | `lindera_sqlite.dll` |
| Windows, ARM64 | `lindera-sqlite-aarch64-pc-windows-msvc-v7.4.3.zip` | `lindera_sqlite.dll` |
| SQLite WASM | `lindera-sqlite-wasm32-unknown-emscripten-v7.4.3.zip` | `lindera_sqlite.wasm` and `lindera_sqlite.js`, see [SQLite WASM](wasm.md) |

For Linux on x86_64:

```sh
curl -fsSL -O https://github.com/lindera/lindera-sqlite/releases/download/v7.4.3/lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip
unzip lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip
```

In PowerShell on Windows, call `curl.exe`, as `curl` is another command in Windows PowerShell, and unpack the archive with `tar`, as Windows has no `unzip`:

```powershell
curl.exe -fsSL -O https://github.com/lindera/lindera-sqlite/releases/download/v7.4.3/lindera-sqlite-x86_64-pc-windows-msvc-v7.4.3.zip
tar -xf lindera-sqlite-x86_64-pc-windows-msvc-v7.4.3.zip
```

The archives of the releases up to 7.4.2 have a dictionary inside the extension. To move from one of them, see [Upgrade](upgrade.md).

## Load the extension

In the SQLite CLI, `.load` takes the path of the file and the name of its entry point, `lindera_fts5_tokenizer_init`:

```sql
.load ./liblindera_sqlite lindera_fts5_tokenizer_init
```

SQLite adds the extension of the file, `.so`, `.dylib`, or `.dll`, when the path has none. Write the path with a directory, `./` for the working directory: on Linux, a path without one is not looked up in the working directory. On Windows, the file is `lindera_sqlite`, without `lib`.

The name of the entry point is needed: without it, SQLite looks for one named after the file, which the extension does not have.

An extension is loaded into a connection, not into a database file. Every connection that uses a table of `lindera_tokenizer` has to load it first, also to read or write a table made earlier. In Python:

```python
import sqlite3

connection = sqlite3.connect("example.db")
connection.enable_load_extension(True)
connection.load_extension("./liblindera_sqlite", entrypoint="lindera_fts5_tokenizer_init")
connection.enable_load_extension(False)
```

The argument `entrypoint` needs Python 3.12 or later. The module `sqlite3` of that Python has to be built with the loading of extensions, which `sqlite3.connect(":memory:").enable_load_extension` tells: the system Python of Ubuntu is, and pyenv builds one that is with `PYTHON_CONFIGURE_OPTS="--enable-loadable-sqlite-extensions"`.

## Check the installation

`.load` prints nothing when the extension loads. A table of `lindera_tokenizer` needs a dictionary: go on with [Quick Start](quickstart.md) or [Configuration](configuration.md).

## Other ways

- [Build the extension from the source](../development/build.md), for example to [embed a dictionary](embedded_dictionaries.md)
- [Link the tokenizer into a Rust application](rust.md)
- [Load the extension into SQLite WASM](wasm.md)
