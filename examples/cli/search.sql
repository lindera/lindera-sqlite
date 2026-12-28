-- Tokenizes text and searches it with FTS5, with a dictionary that is downloaded. Run it in this
-- directory, as README.md says: the paths below and the one in lindera.yml are relative to the
-- working directory.

.load ../../target/release/liblindera_sqlite lindera_fts5_tokenizer_init

-- The tokens of a text. The extension has no function that tokenizes: index the text in a table of
-- FTS5 of its own, and read its tokens back with fts5vocab, in the order of their positions. The
-- filters of lindera.yml drop the particle を, the auxiliary verb た and the 。, and make 35 of 三十五
CREATE VIRTUAL TABLE sample USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
INSERT INTO sample(body) VALUES ('鉛筆を三十五本買った。');
CREATE VIRTUAL TABLE sample_tokens USING fts5vocab(sample, instance);

-- The documents, from a file of a number and a text on each line. .import makes the table documents,
-- with the names of the columns from the first line, id and text
.mode tabs
.import ../../resources/shared/documents.tsv documents

-- The table of FTS5 that tokenizes them with the same configuration
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
INSERT INTO docs(rowid, body) SELECT CAST(id AS INTEGER), text FROM documents;

-- The modes that align the columns, such as box, count a Chinese character as one column wide in
-- the SQLite CLI 3.46.1, and do not align Japanese text
.mode list
.headers on

SELECT term AS surface FROM sample_tokens ORDER BY offset;

-- The documents that each query finds, the best match first: the table tokenizes the query the same
-- way as the documents, OR finds those that have either of the two words, and bm25() is lower for a
-- better match
WITH queries(number, query) AS (VALUES (1, '東京 OR 限定'), (2, '35本'), (3, 'lindera'))
SELECT query, docs.rowid AS id, body, bm25(docs) AS score
FROM queries JOIN docs ON docs MATCH query
ORDER BY number, score, id;
