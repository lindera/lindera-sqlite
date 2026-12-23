// SQLite WASM with the extension lindera-sqlite, and dictionaries in the origin private file system
// (OPFS) of the browser. This file is what an application of your own needs. It works in a page and
// in a worker.
import sqlite3InitModule from '@sqlite.org/sqlite-wasm';
// lindera_sqlite.js, of `make wasm` or of a release.
import { loadLindera } from 'lindera-sqlite';
import { unzipSync } from 'fflate';

let sqlite3;
let files;
let database;

/**
 * Loads SQLite and the extension, and opens a database in memory.
 *
 * In a worker of a page that is isolated (COOP and COEP), `create` can open one in OPFS instead,
 * which stays in the browser: `(sqlite3) => new sqlite3.oo1.OpfsDb('/docs.db')`. The dictionary
 * that its tables use has to be there first (`useDictionary`).
 */
export async function open(create = () => new sqlite3.oo1.DB()) {
  // Both take their .wasm from the directory of this script, once it is bundled.
  sqlite3 ??= await sqlite3InitModule();
  files ??= await loadLindera(sqlite3, { onMessage });
  database?.close();
  database = create(sqlite3);
}

/** The last messages of the extension, which say more than the error of SQLite does. */
const messages = [];

function onMessage(line) {
  messages.push(line);
}

/** Runs SQL, and returns the columns and the rows of the first statement that has a result. */
export function query(sql) {
  messages.length = 0;
  const columns = [];
  try {
    const rows = database.exec({ sql, columnNames: columns, returnValue: 'resultRows' });
    return { columns, rows };
  } catch (error) {
    throw new Error([error.message, ...messages].join('\n'), { cause: error });
  }
}

/** Gives a file to the extension: a configuration file, a user dictionary or a model. */
export function writeFile(path, content) {
  files.write(path, content);
}

/** Opens the directory of the dictionaries in OPFS, or the one of the dictionary `name`. */
async function directory(name, options) {
  let handle = await navigator.storage.getDirectory();
  for (const part of ['lindera-sqlite', name]) {
    if (part) handle = await handle.getDirectoryHandle(part, options);
  }
  return handle;
}

/** The file that is written last, and so tells that the dictionary is whole. */
const LAST_FILE = 'metadata.json';

/** Tells whether OPFS has the dictionary `name`. */
export async function hasDictionary(name) {
  try {
    await (await directory(name)).getFileHandle(LAST_FILE);
    return true;
  } catch (error) {
    if (error.name === 'NotFoundError') return false;
    throw error;
  }
}

/** Downloads the archive of a dictionary, and unpacks it into OPFS as the dictionary `name`. */
export async function downloadDictionary(name, url, onProgress = () => {}) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`cannot download ${url}: ${response.status}`);
  const total = Number(response.headers.get('Content-Length'));
  const chunks = [];
  let loaded = 0;
  const reader = response.body.getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    loaded += value.length;
    onProgress(loaded, total);
  }
  const archive = new Uint8Array(await new Blob(chunks).arrayBuffer());

  const contents = Object.entries(unzipSync(archive))
    .filter(([path]) => !path.endsWith('/'))
    .map(([path, content]) => [path.split('/').pop(), content])
    .sort(([a], [b]) => (a === LAST_FILE) - (b === LAST_FILE));
  const target = await directory(name, { create: true });
  for (const [file, content] of contents) {
    const writable = await (await target.getFileHandle(file, { create: true })).createWritable();
    await writable.write(content);
    await writable.close();
  }
}

/**
 * Makes the tables that name no configuration use the dictionary `name` of OPFS, from the next
 * table or connection on. A table that is open keeps the one it has.
 */
export async function useDictionary(name) {
  files.remove('/lindera');
  for await (const handle of (await directory(name)).values()) {
    files.write(`/lindera/${name}/${handle.name}`, await (await handle.getFile()).arrayBuffer());
  }
  files.write('/lindera/lindera.yml', `segmenter:\n  mode: "normal"\n  dictionary: "/lindera/${name}"\n`);
}

/** Removes the dictionary `name` from OPFS. The tables that are open keep their copy. */
export async function removeDictionary(name) {
  await (await directory()).removeEntry(name, { recursive: true });
}
