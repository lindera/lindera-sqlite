# SQLite WASM

The extension also runs in a browser, in [SQLite WASM](https://sqlite.org/wasm), the official build of SQLite for WebAssembly, which is `@sqlite.org/sqlite-wasm` on npm. The package `lindera-sqlite-wasm` on npm, from 7.4.3 on, has the extension, `lindera_sqlite.wasm`, and the script that loads it, `lindera_sqlite.js`, as SQLite WASM has no `load_extension()`. SQLite WASM itself stays as it is.

## Run the example

[`examples/wasm`](https://github.com/lindera/lindera-sqlite/tree/main/examples/wasm) is a page that splits text into tokens and searches it with FTS5, in the browser alone. Besides Rust, it needs [Emscripten](https://emscripten.org/docs/getting_started/downloads.html) 6.0.9, with `emcc` on the `PATH`, and Node.js 22.12 or later:

```sh
% rustup target add wasm32-unknown-emscripten
% make wasm
% npm ci --prefix examples/wasm
% npm start --prefix examples/wasm
```

Open <http://localhost:8080>. The page downloads IPADIC from the Lindera release once, and keeps it in the browser.

`make wasm` builds the package `lindera-sqlite-wasm` in `target/wasm`, for which it also needs `jq`, and takes `FEATURES` as `make build` does. To run the example with a package that is built already, which needs neither Rust nor Emscripten, name its directory, such as `node_modules/lindera-sqlite-wasm`, in `LINDERA_EXTENSION`.

## Use it in an application

Install the two packages, and load the extension before you open a database:

```sh
% npm install @sqlite.org/sqlite-wasm lindera-sqlite-wasm
```

```js
import sqlite3InitModule from '@sqlite.org/sqlite-wasm';
import { loadLindera } from 'lindera-sqlite-wasm';

const sqlite3 = await sqlite3InitModule();
const files = await loadLindera(sqlite3);
```

Vite and webpack put `lindera_sqlite.wasm` in their output by themselves. With another bundler, such as esbuild, serve the file next to the script that it makes, or give its URL, as in `loadLindera(sqlite3, { module: '/lindera_sqlite.wasm' })`.

Without npm, the archive `lindera-sqlite-wasm32-unknown-emscripten-<tag>.zip` of a [release](https://github.com/lindera/lindera-sqlite/releases) has the same two files, `lindera_sqlite.wasm` and `lindera_sqlite.js`. Serve them from the same directory of your site, and import `loadLindera` from `./lindera_sqlite.js`.

A page has no directories of the computer, so the extension reads the files that the page gives it with `files.write(path, content)`, whose content is a string, an `ArrayBuffer` or a `Uint8Array`. Give it each file of the unpacked dictionary, and a configuration file that names their directory:

```js
for (const name of names) {
  const response = await fetch(`/lindera-ipadic/${name}`);
  files.write(`/lindera/ipadic/${name}`, await response.arrayBuffer());
}
files.write('/lindera/lindera.yml', 'segmenter:\n  mode: "normal"\n  dictionary: "/lindera/ipadic"\n');

const db = new sqlite3.oo1.DB();
db.exec("CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = 'lindera_tokenizer')");
```

`/lindera/lindera.yml` is what `LINDERA_CONFIG_FILE` names elsewhere, and the option `configFile` of `loadLindera` changes it. A table can name another file with [`config`](fts5.md#make-a-table). A user dictionary and the model of `japanese_dependency` are files to give in the same way.

[`examples/wasm/src/database.js`](https://github.com/lindera/lindera-sqlite/blob/main/examples/wasm/src/database.js) also downloads and unpacks a dictionary, and keeps it in the [origin private file system](https://developer.mozilla.org/en-US/docs/Web/API/File_System_API/Origin_private_file_system) (OPFS) of the browser, so that it is downloaded once. The releases on GitHub do not allow a page of another site to read their files (CORS), so host the dictionary yourself.

Keep in mind:

- The files given to the extension are in memory only, so give them each time the page loads, before it opens a database whose tables use them. The database itself can be in OPFS, as SQLite WASM has it
- A dictionary takes memory twice, in the files and in SQLite WASM, whatever the number of the tables that use it. Once a table is open, `files.remove(path)` lets go of the files, and a table opened later needs them again
- When SQLite says `error in tokenizer constructor`, the cause, such as a file that is missing, is on the console, or goes to the function in the option `onMessage`
- SQLite has no interface for this way to load an extension, so a new version of SQLite WASM can stop it from working. It is tested with 3.44.2 and 3.55.0, in Chrome only, and does not support the build of SQLite WASM for 64 bits
