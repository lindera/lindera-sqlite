// Tests of lindera-sqlite in SQLite WASM, and of this example, in the Chrome that is installed.
// `make test-wasm` builds the extension for SQLite WASM and the native one, and downloads the
// archive of IPADIC, which LINDERA_TEST_ARCHIVE names, the directory of the same dictionary, and
// the model of the dependency filter for it.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { after, before, describe, test } from 'node:test';
import puppeteer from 'puppeteer-core';
import { bundle, serve } from '../server.js';

const example = resolve(import.meta.dirname, '..');
const repository = resolve(example, '../..');
const archive = resolve(repository, process.env.LINDERA_TEST_ARCHIVE);
const dictionary = resolve(repository, process.env.LINDERA_TEST_DICTIONARY);
const model = resolve(repository, process.env.LINDERA_TEST_MODEL);
const library = process.platform === 'darwin' ? 'liblindera_sqlite.dylib' : 'liblindera_sqlite.so';

/** The versions of SQLite WASM that the extension is tested with: the oldest and the newest. */
const VERSIONS = {
  '3.44.2': { package: 'sqlite-wasm-oldest', directory: 'sqlite-wasm/jswasm' },
  '3.55.0': { package: '@sqlite.org/sqlite-wasm', directory: 'dist' },
};

let browser;
let server;
let origin;
/** The scripts and the pages of the tests, by path. */
const texts = new Map();

before(async () => {
  for (const [version, { package: name }] of Object.entries(VERSIONS)) {
    const script = (contents) =>
      bundle({
        alias: { '@sqlite.org/sqlite-wasm': name },
        stdin: { contents, resolveDir: join(example, 'src') },
      });
    texts.set(`/${version}/test.html`, '<!doctype html><script type="module" src="test.js"></script>');
    texts.set(
      `/${version}/test.js`,
      await script("import * as database from './database.js'; window.database = database;"),
    );
    // Keeps a table in OPFS, and answers with what a search finds there.
    texts.set(
      `/${version}/worker.js`,
      await script(`
        import * as database from './database.js';
        const run = async () => {
          const create = (sqlite3) => new sqlite3.oo1.OpfsDb('/${version}.db');
          await database.open(create);
          await database.useDictionary('ipadic');
          database.query("CREATE VIRTUAL TABLE IF NOT EXISTS docs USING fts5(body, tokenize = 'lindera_tokenizer')");
          database.query("INSERT INTO docs VALUES ('東京都に住む')");
          await database.open(create);
          return database.query("SELECT count(*) FROM docs WHERE docs MATCH '東京'").rows;
        };
        run().then(postMessage, (error) => postMessage(String(error)));
      `),
    );
  }
  server = await serve({
    route: (path) => {
      if (texts.has(path)) return { text: texts.get(path) };
      if (path === '/dictionaries/ipadic.zip') return { file: archive };
      if (path.startsWith('/ipadic/')) return { file: join(dictionary, path.slice('/ipadic/'.length)) };
      if (path === '/dependency.model') return { file: model };
      const [, version, file] = path.match(/^\/([\d.]+)\/(sqlite3[\w-]*\.\w+)$/) ?? [];
      if (version) {
        const { package: name, directory } = VERSIONS[version];
        return { file: join(example, 'node_modules', name, directory, file) };
      }
      if (/^\/[\d.]+\/lindera_sqlite\.wasm$/.test(path)) {
        return { file: join(repository, 'target/wasm/lindera_sqlite.wasm') };
      }
      return undefined;
    },
  });
  origin = `http://127.0.0.1:${server.address().port}`;
  // The runner of the CI does not let Chrome make its sandbox.
  const args = process.env.CI ? ['--no-sandbox'] : [];
  browser = await puppeteer.launch({ channel: 'chrome', args });
});

after(async () => {
  await browser?.close();
  server?.close();
});

const TOKENS = `CREATE VIRTUAL TABLE IF NOT EXISTS tokens USING fts5vocab(texts, instance);
  SELECT doc, "offset", term FROM tokens ORDER BY doc, "offset", term`;

/** The configuration of resources/ for IPADIC, with the dictionary in `path`. */
function resource(file, path) {
  const content = readFileSync(join(repository, 'resources', file), 'utf8');
  const changed = content.replace(/^( {2}dictionary: ).*$/m, `$1"${path}"`);
  assert.notEqual(changed, content);
  return changed;
}

for (const version of Object.keys(VERSIONS)) {
  describe(`SQLite WASM ${version}`, () => {
    let context;
    let page;

    before(async () => {
      context = await browser.createBrowserContext();
      page = await context.newPage();
      await page.goto(`${origin}/${version}/test.html`);
      await page.waitForFunction(() => window.database);
      await call('open');
      await call('downloadDictionary', 'ipadic', '/dictionaries/ipadic.zip');
    });

    after(async () => {
      await context?.close();
    });

    /** Calls a function of database.js in the page. */
    async function call(name, ...args) {
      return await page.evaluate((name, args) => window.database[name](...args), name, args);
    }

    /** Gives the files of a server to the extension, by their paths. */
    async function fetchFiles(urls) {
      await page.evaluate(async (urls) => {
        for (const [path, url] of Object.entries(urls)) {
          window.database.writeFile(path, await (await fetch(url)).arrayBuffer());
        }
      }, urls);
    }

    /** Indexes the texts in a new table, and returns the rows of its tokens. */
    async function index(bodies, options = '') {
      const values = bodies.map((body) => `('${body.replaceAll("'", "''")}')`).join(', ');
      await call('query', 'DROP TABLE IF EXISTS texts');
      await call(
        'query',
        `CREATE VIRTUAL TABLE texts USING fts5(body, tokenize = "lindera_tokenizer ${options}");
         INSERT INTO texts VALUES ${values}`,
      );
      return (await call('query', TOKENS)).rows;
    }

    async function terms(text, options) {
      return (await index([text], options)).map(([, , term]) => term);
    }

    test('is the version of the test', async () => {
      assert.deepEqual((await call('query', 'SELECT sqlite_version()')).rows, [[version]]);
    });

    test('takes a dictionary from the origin private file system', async () => {
      await call('useDictionary', 'ipadic');
      assert.deepEqual(await terms('東京都に住む'), ['東京', '都', 'に', '住む']);
      const { rows } = await call(
        'query',
        "SELECT highlight(texts, 0, '[', ']') FROM texts WHERE texts MATCH '東京都'",
      );
      assert.deepEqual(rows, [['[東京都]に住む']]);
    });

    test('takes a dictionary over HTTP', async () => {
      const files = ['metadata.json', 'dict.trie', 'dict.valsidx', 'dict.vals', 'dict.wordsidx'];
      files.push('dict.words', 'matrix.mtx', 'char_def.bin', 'unk.bin');
      await fetchFiles(Object.fromEntries(files.map((file) => [`/http/${file}`, `/ipadic/${file}`])));
      await call('writeFile', '/http.yml', 'segmenter:\n  mode: "normal"\n  dictionary: "/http"\n');
      assert.deepEqual(await terms('東京都に住む', "config '/http.yml'"), ['東京', '都', 'に', '住む']);
    });

    test('takes a user dictionary, and a configuration file that changes', async () => {
      const text = '東京スカイツリーに行く';
      const config = 'segmenter:\n  mode: "normal"\n  dictionary: "/lindera/ipadic"\n';
      await call('useDictionary', 'ipadic');
      await call('writeFile', '/user.yml', config);
      assert.notEqual((await terms(text, "config '/user.yml'"))[0], '東京スカイツリー');

      await call('writeFile', '/words.csv', '東京スカイツリー,カスタム名詞,トウキョウスカイツリー\n');
      await call('writeFile', '/user.yml', `${config}  user_dictionary: "/words.csv"\n`);
      assert.deepEqual(await terms(text, "config '/user.yml'"), ['東京スカイツリー', 'に', '行く']);
    });

    test('names the file that it cannot read', async () => {
      await assert.rejects(terms('東京', "config '/missing.yml'"), /\/missing\.yml/);
      await call('writeFile', '/broken.yml', 'segmenter:\n  mode: "normal"\n  dictionary: "/none"\n');
      await assert.rejects(terms('東京', "config '/broken.yml'"), /\/broken\.yml: .*\/none/);
    });

    test('gives the tokens of the native extension', async () => {
      const documents = readFileSync(join(repository, 'examples/documents.tsv'), 'utf8');
      const bodies = documents.trim().split('\n').slice(1).map((line) => line.split('\t')[1]);
      bodies.push('Ｌｉｎｄｅｒａは形態素解析ｴﾝｼﾞﾝです。ユーザー辞書も利用可能です。');
      const filter =
        'token_filters:\n  - kind: "japanese_dependency"\n    args:\n      model: "MODEL"\n' +
        '  - kind: "japanese_dependency_pair"\n    args:\n      form: "word"\n';
      const pairs = (path) => `segmenter:\n  mode: "normal"\n  dictionary: "${path}"\n${filter}`;

      const temporary = mkdtempSync(join(tmpdir(), 'lindera-sqlite-'));
      const native = new DatabaseSync(':memory:', { allowExtension: true });
      try {
        native.loadExtension(join(repository, 'target/release', library), 'lindera_fts5_tokenizer_init');
        await call('useDictionary', 'ipadic');
        await fetchFiles({ '/dependency.model': '/dependency.model' });
        for (const config of [(path) => resource('lindera.yml', path), pairs]) {
          const file = join(temporary, 'lindera.yml');
          writeFileSync(file, config(dictionary).replace('MODEL', model));
          native.exec(`DROP TABLE IF EXISTS texts;
            CREATE VIRTUAL TABLE texts USING fts5(body, tokenize = "lindera_tokenizer config '${file}'")`);
          const insert = native.prepare('INSERT INTO texts VALUES (?)');
          for (const body of bodies) insert.run(body);
          native.exec(TOKENS.split(';')[0]);
          const expected = native.prepare(TOKENS.split(';')[1]).all().map(Object.values);
          assert.ok(expected.length > bodies.length);

          await call('writeFile', '/native.yml', config('/lindera/ipadic').replace('MODEL', '/dependency.model'));
          assert.deepEqual(await index(bodies, "config '/native.yml'"), expected);
        }
      } finally {
        native.close();
        rmSync(temporary, { recursive: true });
      }
    });

    test('has a dictionary in memory once, whatever the number of the tables', async () => {
      await call('useDictionary', 'ipadic');
      const size = () => page.evaluate(() => window.sqlite3.wasm.heap8u().length);
      const table = (name) =>
        call('query', `CREATE VIRTUAL TABLE ${name} USING fts5(body, tokenize = 'lindera_tokenizer')`);
      await page.evaluate(() =>
        window.database.open((sqlite3) => {
          window.sqlite3 = sqlite3;
          return new sqlite3.oo1.DB();
        }),
      );
      await table('one');
      const before = await size();
      for (const name of ['two', 'three', 'four', 'five']) await table(name);
      assert.ok((await size()) - before < 10e6, `${before} bytes grew to ${await size()}`);

      // And lets go of it with the last table: opening again and again takes no more memory.
      for (let i = 0; i < 5; i++) {
        await call('useDictionary', 'ipadic');
        await call('open');
        await table('one');
      }
      assert.ok((await size()) - before < 80e6, `${before} bytes grew to ${await size()}`);
    });

    test('keeps a table in the origin private file system', async () => {
      const search = () =>
        page.evaluate(
          (url) =>
            new Promise((done) => {
              const worker = new Worker(url, { type: 'module' });
              worker.onmessage = ({ data }) => {
                worker.terminate();
                done(data);
              };
            }),
          `/${version}/worker.js`,
        );
      assert.deepEqual(await search(), [[1]]);
      assert.deepEqual(await search(), [[2]]);
    });
  });
}

test('the example downloads a dictionary once, and runs its queries', async () => {
  const context = await browser.createBrowserContext();
  const app = await context.newPage();
  const requests = [];
  app.on('request', (request) => requests.push(new URL(request.url()).pathname));
  const status = (pattern) =>
    app.waitForFunction(
      (source) => {
        const { dataset, textContent } = document.getElementById('status');
        if (dataset.state === 'error') throw new Error(textContent);
        return new RegExp(source).test(textContent);
      },
      {},
      pattern.source,
    );
  const cells = () =>
    app.$$eval('#result tbody tr', (rows) => rows.map((row) => [...row.cells].map((cell) => cell.textContent)));

  await app.goto(origin);
  await status(/is ready/);
  await app.click('#run');
  await status(/rows in/);
  assert.deepEqual((await cells()).map(([, term]) => term), [
    'すもも', 'も', 'もも', 'も', 'もも', 'の', 'うち',
  ]);

  await app.select('#example', 'search');
  await app.click('#run');
  await status(/^3 rows in/);
  assert.deepEqual((await cells()).map(([id, body]) => [id, body]), [
    ['2', '[東京]国際空港で[限定]のお土産を買った。'],
    ['1', '関西国際空港[限定]トートバッグを買った。'],
    ['3', '関西の空港から[東京]へ飛んだ。'],
  ]);

  await app.reload();
  await status(/is ready/);
  assert.equal(requests.filter((path) => path.startsWith('/dictionaries/')).length, 1);
  await context.close();
});
