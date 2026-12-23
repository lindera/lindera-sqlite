// The server of the example, for this computer only: `npm start`.
import { createReadStream, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, resolve } from 'node:path';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { build } from 'esbuild';

const here = import.meta.dirname;
const { version } = JSON.parse(readFileSync(join(here, 'package.json')));

/**
 * The directory with lindera_sqlite.js and lindera_sqlite.wasm, which `make wasm` builds.
 * LINDERA_EXTENSION names another one, such as that of an unpacked archive of a release, relative to
 * the directory where npm was called, which npm gives in INIT_CWD.
 */
const EXTENSION = process.env.LINDERA_EXTENSION
  ? resolve(process.env.INIT_CWD ?? '.', process.env.LINDERA_EXTENSION)
  : join(here, '../../target/wasm');

/** The official SQLite WASM: its module, and the script of its VFS for OPFS, which it starts. */
const SQLITE = join(here, 'node_modules/@sqlite.org/sqlite-wasm/dist');

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
  '.zip': 'application/zip',
};

/**
 * Bundles a script of the example with the packages that it imports, and with the lindera_sqlite.js
 * of the directory `extension`.
 */
export async function bundle({ alias, ...options }, extension = EXTENSION) {
  const { outputFiles } = await build({
    alias: { 'lindera-sqlite': join(extension, 'lindera_sqlite.js'), ...alias },
    bundle: true,
    define: { LINDERA_VERSION: JSON.stringify(version) },
    format: 'esm',
    target: 'es2022',
    write: false,
    ...options,
  });
  return outputFiles[0].text;
}

/**
 * Starts the server.
 *
 * `route` gets the path of each request first, and can answer it with a text or with the path of a
 * file (`{ text }` or `{ file }`).
 */
export async function serve({ port = 0, extension = EXTENSION, route = () => undefined } = {}) {
  // Fails here rather than in the page when the extension is not built.
  statSync(join(extension, 'lindera_sqlite.wasm'));
  const app = await bundle({ entryPoints: [join(here, 'src/app.js')] }, extension);

  const find = (path) => {
    if (path === '/') return { file: join(here, 'index.html') };
    if (path === '/app.js') return { text: app };
    if (path === '/lindera_sqlite.wasm') return { file: join(extension, 'lindera_sqlite.wasm') };
    if (path === '/sqlite3.wasm') return { file: join(SQLITE, 'sqlite3.wasm') };
    if (path === '/sqlite3-opfs-async-proxy.js') return { file: join(SQLITE, path) };
    // GitHub does not let a page of another origin read the files of a release, so they go through
    // this server. An application of your own has to host the dictionary itself.
    const dictionary = path.match(/^\/dictionaries\/([a-z-]+)\.zip$/);
    if (dictionary) {
      const name = `lindera-${dictionary[1]}-${version}.zip`;
      return { url: `https://github.com/lindera/lindera/releases/download/v${version}/${name}` };
    }
    return undefined;
  };

  const server = createServer(async (request, response) => {
    const { pathname } = new URL(request.url, 'http://localhost');
    try {
      const found = route(pathname) ?? find(pathname);
      const headers = {
        'Content-Type': TYPES[extname(pathname) || '.html'] ?? 'application/octet-stream',
        // SQLite WASM keeps a database in OPFS only in a page that these two headers isolate. The
        // example has its database in memory, and works without them.
        'Cross-Origin-Embedder-Policy': 'require-corp',
        'Cross-Origin-Opener-Policy': 'same-origin',
      };
      let body;
      if (found?.text !== undefined) {
        body = Readable.from([Buffer.from(found.text)]);
        headers['Content-Length'] = Buffer.byteLength(found.text);
      } else if (found?.file) {
        headers['Content-Length'] = statSync(found.file).size;
        body = createReadStream(found.file);
      } else if (found?.url) {
        const upstream = await fetch(found.url);
        if (!upstream.ok) throw new Error(`${found.url}: ${upstream.status}`);
        headers['Content-Length'] = upstream.headers.get('Content-Length');
        body = Readable.fromWeb(upstream.body);
      } else {
        response.writeHead(404).end();
        return;
      }
      response.writeHead(200, headers);
      if (request.method === 'HEAD') {
        body.destroy();
        response.end();
      } else {
        await pipeline(body, response);
      }
    } catch (error) {
      console.error(`${pathname}: ${error.message}`);
      if (response.headersSent) response.destroy();
      else response.writeHead(error.code === 'ENOENT' ? 404 : 502).end();
    }
  });
  await new Promise((listening, failed) => {
    server.once('error', failed);
    server.listen(port, '127.0.0.1', listening);
  });
  return server;
}

if (process.argv[1] === import.meta.filename) {
  const server = await serve({ port: Number(process.env.PORT ?? 8080) });
  console.log(`Open http://localhost:${server.address().port} in a browser. Ctrl+C stops the server.`);
}
