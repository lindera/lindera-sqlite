// The page of the example: it wires the form to database.js.
import * as database from './database.js';

/** The dictionaries of the Lindera release, with a text to try each of them. */
const DICTIONARIES = {
  ipadic: { label: 'Japanese (IPADIC)', text: 'すもももももももものうち' },
  unidic: { label: 'Japanese (UniDic)', text: 'すもももももももものうち' },
  'ko-dic': { label: 'Korean (ko-dic)', text: '한국어의형태소분석을실시할수있습니다' },
  'cc-cedict': { label: 'Chinese (CC-CEDICT)', text: '可以进行中文形态学分析' },
  jieba: { label: 'Chinese (Jieba)', text: '可以进行中文形态学分析' },
};

const EXAMPLES = {
  tokens: (text) => `DROP TABLE IF EXISTS texts;
CREATE VIRTUAL TABLE texts USING fts5(body, tokenize = 'lindera_tokenizer');
INSERT INTO texts VALUES ('${text}');

CREATE VIRTUAL TABLE IF NOT EXISTS tokens USING fts5vocab(texts, instance);
SELECT "offset", term FROM tokens ORDER BY "offset";`,

  search: () => `DROP TABLE IF EXISTS docs;
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = 'lindera_tokenizer');
INSERT INTO docs (rowid, body) VALUES
  (1, '関西国際空港限定トートバッグを買った。'),
  (2, '東京国際空港で限定のお土産を買った。'),
  (3, '関西の空港から東京へ飛んだ。'),
  (4, '大阪で全文検索の実験をした。');

SELECT rowid, highlight(docs, 0, '[', ']') AS body, bm25(docs) AS score
FROM docs
WHERE docs MATCH '東京 OR 限定'
ORDER BY score;`,
};

const element = (id) => document.getElementById(id);
/** A dictionary is for one version of Lindera, so a new version does not use the one of the old. */
const storedName = (name) => `${name}-${LINDERA_VERSION}`;
const megabytes = (bytes) => (bytes / 1e6).toFixed(1);

function status(text, state = 'ready') {
  element('status').textContent = text;
  element('status').dataset.state = state;
}

/** Runs a task with the form disabled, and shows its error. */
async function busy(task) {
  element('form').disabled = true;
  try {
    await task();
  } catch (error) {
    console.error(error);
    status(error.message, 'error');
  } finally {
    element('form').disabled = false;
  }
}

/** Uses the selected dictionary, which is downloaded on the first use. */
async function selectDictionary() {
  const name = element('dictionary').value;
  const stored = storedName(name);
  if (!(await database.hasDictionary(stored))) {
    status('Downloading the dictionary…', 'busy');
    await database.downloadDictionary(stored, `/dictionaries/${name}.zip`, (loaded, total) => {
      const of = total ? ` of ${megabytes(total)}` : '';
      status(`Downloading the dictionary: ${megabytes(loaded)}${of} MB`, 'busy');
    });
  }
  await database.useDictionary(stored);
  status(`${DICTIONARIES[name].label} is ready`);
}

function showExample() {
  const { text } = DICTIONARIES[element('dictionary').value];
  element('sql').value = EXAMPLES[element('example').value](text);
}

async function run() {
  status('Running…', 'busy');
  const start = performance.now();
  const { columns, rows } = database.query(element('sql').value);
  const time = Math.round(performance.now() - start);

  const table = document.createElement('table');
  const header = table.createTHead().insertRow();
  for (const column of columns) {
    const cell = document.createElement('th');
    cell.textContent = column;
    header.append(cell);
  }
  const body = table.createTBody();
  for (const row of rows) {
    const line = body.insertRow();
    for (const value of row) line.insertCell().textContent = String(value);
  }
  element('result').replaceChildren(table);
  status(`${rows.length} rows in ${time} ms`);
}

for (const [name, { label }] of Object.entries(DICTIONARIES)) {
  element('dictionary').append(new Option(label, name));
}
element('dictionary').addEventListener('change', () => {
  showExample();
  busy(selectDictionary);
});
element('example').addEventListener('change', showExample);
element('run').addEventListener('click', () => busy(run));
element('remove').addEventListener('click', () =>
  busy(async () => {
    await database.removeDictionary(storedName(element('dictionary').value));
    status('Removed the dictionary. Select one to download it again');
    element('dictionary').selectedIndex = -1;
  }),
);

showExample();
await busy(async () => {
  status('Loading SQLite and the extension…', 'busy');
  await database.open();
  await selectDictionary();
});
