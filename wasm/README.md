# lindera-sqlite-wasm

[lindera-sqlite](https://github.com/lindera/lindera-sqlite) for the browser: the tokenizer `lindera_tokenizer`, for full-text search of Japanese, Korean and Chinese with the FTS5 of [SQLite WASM](https://sqlite.org/wasm), the official build of SQLite for WebAssembly.

```sh
npm install @sqlite.org/sqlite-wasm lindera-sqlite-wasm
```

```js
import sqlite3InitModule from '@sqlite.org/sqlite-wasm';
import { loadLindera } from 'lindera-sqlite-wasm';

const sqlite3 = await sqlite3InitModule();
const files = await loadLindera(sqlite3);
```

The package has no dictionary. Take one of the same version from the [release of Lindera](https://github.com/lindera/lindera/releases), and give its files to the extension with `files.write(path, content)`.

[SQLite WASM](https://lindera.github.io/lindera-sqlite/guide/wasm.html) in the documentation of lindera-sqlite has the rest: the dictionary and its configuration file, the bundlers, the versions of SQLite WASM that it is tested with, the limits, and an example.
