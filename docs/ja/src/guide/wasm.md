# SQLite WASM

拡張はブラウザーでも、WebAssembly 用の SQLite の公式のビルド [SQLite WASM](https://sqlite.org/wasm)（npm の `@sqlite.org/sqlite-wasm`）で動きます。SQLite WASM には `load_extension()` がないので、npm のパッケージ `lindera-sqlite-wasm`（7.4.3 から）に、拡張 `lindera_sqlite.wasm` と、それを読み込むスクリプト `lindera_sqlite.js` が入っています。SQLite WASM そのものはそのまま使います。

## 例の実行

[`examples/wasm`](https://github.com/lindera/lindera-sqlite/tree/main/examples/wasm) は、ブラウザーだけでテキストをトークンに分け、FTS5 で検索するページです。Rust のほかに、`emcc` が `PATH` にある [Emscripten](https://emscripten.org/docs/getting_started/downloads.html) 6.0.9 と、Node.js 22.12 以降が必要です。

```sh
% rustup target add wasm32-unknown-emscripten
% make wasm
% npm ci --prefix examples/wasm
% npm start --prefix examples/wasm
```

<http://localhost:8080> を開きます。ページは Lindera のリリースから IPADIC を一度ダウンロードし、ブラウザーに保存します。

`make wasm` は `target/wasm` にパッケージ `lindera-sqlite-wasm` をビルドし、そのために `jq` も必要です。`make build` と同じく `FEATURES` を受け取ります。ビルド済みのパッケージで例を実行するには、`node_modules/lindera-sqlite-wasm` のようなそのディレクトリを `LINDERA_EXTENSION` に指定します。このときは Rust も Emscripten も要りません。

## アプリケーションでの使い方

2 つのパッケージをインストールし、データベースを開く前に拡張を読み込みます。

```sh
% npm install @sqlite.org/sqlite-wasm lindera-sqlite-wasm
```

```js
import sqlite3InitModule from '@sqlite.org/sqlite-wasm';
import { loadLindera } from 'lindera-sqlite-wasm';

const sqlite3 = await sqlite3InitModule();
const files = await loadLindera(sqlite3);
```

Vite と webpack は、`lindera_sqlite.wasm` を自分で出力に入れます。esbuild のようなほかのバンドラーでは、出力したスクリプトの隣にこのファイルを置いて配信するか、`loadLindera(sqlite3, { module: '/lindera_sqlite.wasm' })` のように URL を渡します。

npm を使わないときは、[リリース](https://github.com/lindera/lindera-sqlite/releases)のアーカイブ `lindera-sqlite-wasm32-unknown-emscripten-<tag>.zip` に、同じ 2 つのファイル `lindera_sqlite.wasm` と `lindera_sqlite.js` があります。サイトの同じディレクトリから配信し、`./lindera_sqlite.js` から `loadLindera` を import します。

ページはコンピューターのディレクトリを持たないので、拡張は、ページが `files.write(path, content)` で渡したファイルを読みます。content は文字列、`ArrayBuffer`、`Uint8Array` のどれかです。展開した辞書のファイルを 1 つずつ渡し、そのディレクトリを指定した設定ファイルも渡します。

```js
for (const name of names) {
  const response = await fetch(`/lindera-ipadic/${name}`);
  files.write(`/lindera/ipadic/${name}`, await response.arrayBuffer());
}
files.write('/lindera/lindera.yml', 'segmenter:\n  mode: "normal"\n  dictionary: "/lindera/ipadic"\n');

const db = new sqlite3.oo1.DB();
db.exec("CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = 'lindera_tokenizer')");
```

`/lindera/lindera.yml` は、ほかの環境で `LINDERA_CONFIG_FILE` が指定するものに当たり、`loadLindera` のオプション `configFile` で変えられます。表は [`config`](fts5.md#表の作成) で別のファイルを指定できます。ユーザー辞書と `japanese_dependency` のモデルも、同じように渡すファイルです。

[`examples/wasm/src/database.js`](https://github.com/lindera/lindera-sqlite/blob/main/examples/wasm/src/database.js) は、辞書をダウンロードして展開し、一度のダウンロードで済むようにブラウザーの [origin private file system](https://developer.mozilla.org/en-US/docs/Web/API/File_System_API/Origin_private_file_system)（OPFS）に保存します。GitHub のリリースは、ほかのサイトのページにファイルを読ませない（CORS）ので、辞書は自分で配信します。

注意:

- 拡張に渡したファイルはメモリーの中にしかないので、ページを読み込むたびに、それを使う表のあるデータベースを開く前に渡します。データベースそのものは、SQLite WASM の機能で OPFS に置けます
- 辞書は、使う表の数によらず、ファイルと SQLite WASM の中で 2 回分のメモリーを使います。表を開いた後は、`files.remove(path)` でファイルを手放せます。後で開く表には、またファイルが必要です
- SQLite が `error in tokenizer constructor` を返すと、ファイルがないなどの原因が、コンソールか、オプション `onMessage` の関数に出ます
- この拡張の読み込み方には SQLite のインターフェースがないので、SQLite WASM の新しい版で動かなくなることがあります。3.44.2 と 3.55.0 で、Chrome でだけ試していて、64 ビット版の SQLite WASM のビルドには対応していません
