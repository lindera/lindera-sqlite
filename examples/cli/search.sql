-- Tokenizes text and searches it with FTS5, with a dictionary that is downloaded. Run it in this
-- directory, as README.md says: the paths below and the one in lindera.yml are relative to the
-- working directory.

.load ../../target/release/liblindera_sqlite lindera_fts5_tokenizer_init
-- The modes that align the columns, such as box, count a Chinese character as one column wide in
-- the SQLite CLI 3.46.1, and do not align Japanese text
.mode list
.headers on

-- The tokens of a text. The extension has no function that tokenizes: index the text in a table of
-- FTS5 of its own, and read its tokens back with fts5vocab, in the order of their positions
CREATE VIRTUAL TABLE sample USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
INSERT INTO sample(body) VALUES ('東京に行く');
CREATE VIRTUAL TABLE sample_tokens USING fts5vocab(sample, instance);
SELECT term AS surface FROM sample_tokens ORDER BY offset;

-- The documents, in a table of FTS5 that tokenizes them with the same configuration
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
INSERT INTO docs(rowid, body) VALUES
  (1, '関西国際空港限定トートバッグを買った。'),
  (2, '東京国際空港で限定のお土産を買った。'),
  (3, '関西の空港から東京へ飛んだ。'),
  (4, '大阪で全文検索の実験をした。');

-- The documents that have any of the words of the query, which the table tokenizes the same way.
-- bm25() is lower for a better match
SELECT rowid AS id, body, bm25(docs) AS score
FROM docs
WHERE docs MATCH '東京 OR 限定'
ORDER BY score;
