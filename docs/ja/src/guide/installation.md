# インストール

拡張は 1 つの共有ライブラリです。リリースからダウンロードし、SQLite に読み込みます。

## SQLite の確認

拡張には、FTS5 と拡張の読み込みを有効にしてビルドした SQLite 3.20.0 以降が必要です。SQLite CLI で確かめます。

```sql
SELECT sqlite_version(), sqlite_compileoption_used('ENABLE_FTS5');
```

```text
3.46.1|1
```

FTS5 が組み込まれていれば、2 列目は 1 です。拡張は 3.20.0 より古い SQLite には読み込まれません。FTS5 に届くのに、SQLite 3.20.0 で追加された `sqlite3_bind_pointer` を使うためです。

macOS の SQLite CLI（`/usr/bin/sqlite3`）は、拡張の読み込みを無効にしてビルドされています。Homebrew の SQLite をインストールし、フルパスで起動します。Homebrew はこれを `PATH` に入れません。

```sh
brew install sqlite
"$(brew --prefix sqlite)/bin/sqlite3"
```

## 拡張のダウンロード

[リリース](https://github.com/lindera/lindera-sqlite/releases)には、プラットフォームごとに 1 つのアーカイブがあります。

| プラットフォーム | アーカイブ | ファイル |
| --- | --- | --- |
| Linux、x86_64 | `lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip` | `liblindera_sqlite.so` |
| Linux、ARM64 | `lindera-sqlite-aarch64-unknown-linux-gnu-v7.4.3.zip` | `liblindera_sqlite.so` |
| macOS、Intel | `lindera-sqlite-x86_64-apple-darwin-v7.4.3.zip` | `liblindera_sqlite.dylib` |
| macOS、Apple シリコン | `lindera-sqlite-aarch64-apple-darwin-v7.4.3.zip` | `liblindera_sqlite.dylib` |
| Windows、x86_64 | `lindera-sqlite-x86_64-pc-windows-msvc-v7.4.3.zip` | `lindera_sqlite.dll` |
| Windows、ARM64 | `lindera-sqlite-aarch64-pc-windows-msvc-v7.4.3.zip` | `lindera_sqlite.dll` |
| SQLite WASM | `lindera-sqlite-wasm32-unknown-emscripten-v7.4.3.zip` | `lindera_sqlite.wasm` と `lindera_sqlite.js`。[SQLite WASM](wasm.md) を参照 |

x86_64 の Linux では、次のようにします。

```sh
curl -fsSL -O https://github.com/lindera/lindera-sqlite/releases/download/v7.4.3/lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip
unzip lindera-sqlite-x86_64-unknown-linux-gnu-v7.4.3.zip
```

Windows の PowerShell では、`curl.exe` を呼び、`tar` でアーカイブを展開します。Windows PowerShell の `curl` は別のコマンドで、Windows には `unzip` がないためです。

```powershell
curl.exe -fsSL -O https://github.com/lindera/lindera-sqlite/releases/download/v7.4.3/lindera-sqlite-x86_64-pc-windows-msvc-v7.4.3.zip
tar -xf lindera-sqlite-x86_64-pc-windows-msvc-v7.4.3.zip
```

7.4.2 までのリリースのアーカイブは、拡張に辞書を組み込んでいます。それらから移る手順は[アップグレード](upgrade.md)にあります。

## 拡張の読み込み

SQLite CLI では、`.load` にファイルのパスと入口の関数の名前 `lindera_fts5_tokenizer_init` を渡します。

```sql
.load ./liblindera_sqlite lindera_fts5_tokenizer_init
```

パスに拡張子がなければ、SQLite が `.so`、`.dylib`、`.dll` を補います。パスにはディレクトリを付けます。作業ディレクトリなら `./` です。Linux では、ディレクトリのないパスを作業ディレクトリから探しません。Windows のファイルは `lib` のない `lindera_sqlite` です。

入口の関数の名前は省けません。省くと、SQLite はファイル名から作った名前の関数を探し、拡張にはその関数がありません。

拡張は、データベースのファイルではなく接続に読み込みます。`lindera_tokenizer` の表を使う接続は、どれも先に拡張を読み込みます。前に作った表を読み書きするときも同じです。Python では次のようにします。

```python
import sqlite3

connection = sqlite3.connect("example.db")
connection.enable_load_extension(True)
connection.load_extension("./liblindera_sqlite", entrypoint="lindera_fts5_tokenizer_init")
connection.enable_load_extension(False)
```

引数 `entrypoint` には Python 3.12 以降が必要です。その Python のモジュール `sqlite3` は、拡張の読み込みを有効にしてビルドされている必要があり、`sqlite3.connect(":memory:").enable_load_extension` があるかで分かります。Ubuntu のシステムの Python は有効で、pyenv では `PYTHON_CONFIGURE_OPTS="--enable-loadable-sqlite-extensions"` を付けてビルドすると有効になります。

## インストールの確認

拡張が読み込まれると、`.load` は何も表示しません。`lindera_tokenizer` の表には辞書が必要です。[クイックスタート](quickstart.md)か[設定](configuration.md)に進みます。

## ほかの方法

- [ソースから拡張をビルドする](../development/build.md)。たとえば[辞書を組み込む](embedded_dictionaries.md)とき
- [Rust のアプリケーションにトークナイザーを組み込む](rust.md)
- [SQLite WASM に拡張を読み込む](wasm.md)
