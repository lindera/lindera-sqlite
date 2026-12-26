# Dependency Pairs

The dependencies that the token filter `japanese_dependency` finds ([Dependency Analysis](dependency.md)) can rank the documents of a search: a document whose words relate as those of the query comes first. The relation is a pair of words, the word of a bunsetsu and the word of the bunsetsu it depends on, such as `頭痛>治す` from 頭痛を治す, or `頭痛/を>治す` with the particle.

There are two ways to search with the pairs: an application makes them itself, and keeps them in a table of its own, as the examples of the repository do; or the extension indexes them, in tables of FTS5 next to the table of the words.

## The examples

The pairs cannot reach the index of a table of words through `lindera_tokenizer`, so the examples call Lindera themselves to make the pairs, and keep them in a table of their own. [`examples/README.md`](https://github.com/lindera/lindera-sqlite/blob/main/examples/README.md) lists the examples, and the README of each says how to run it, and shows its output and how to read it:

| Example | What it shows |
| --- | --- |
| [Search with dependency pairs](https://github.com/lindera/lindera-sqlite/blob/main/examples/rust/README.md) | In Rust, five ways to query the same index, three with the words alone and two with the pairs, with IPADIC and [with UniDic](https://github.com/lindera/lindera-sqlite/blob/main/examples/rust/README.md#with-unidic) |
| [Compare with vector search](https://github.com/lindera/lindera-sqlite/blob/main/examples/python/README.md) | In Python, the words and the pairs next to vector search with sqlite-vec, reciprocal rank fusion and a reranker |
| [Check the direction of a relation](https://github.com/lindera/lindera-sqlite/blob/main/examples/python/direction/README.md) | In Python, whether each way tells apart two documents that differ in the direction of a relation alone, on 300 groups of sentences |
| [Search Wikinews in a web application](https://github.com/lindera/lindera-sqlite/blob/main/examples/wikinews/README.md) | In a browser, the articles of the Japanese Wikinews by keywords, by vectors with sqlite-vec, and by the hybrid of the two, with a switch for the pairs, which the extension indexes there |

Run the first one with IPADIC, from the root of the repository: build the extension with the dictionary, and run the example, whose package, `examples/rust`, has the dictionary and the model of the dependency filter as features of its own:

```sh
make debug FEATURES=embed-ipadic
LINDERA_SQLITE_LIB_DIR=$PWD/target/debug cargo run --manifest-path examples/rust/Cargo.toml --bin dependency_pairs --features=embed-ipadic,embed-dependency-ipadic
```

The weights of its way OR + pairs, 1 for a pair without the particle and 0.05 for a pair with it, are measured on a set of Japanese quiz questions: see [Measuring the Weights](measuring_weights.md).

## Index the pairs

The extension can also index the pairs, in a table of FTS5 for each form of the pairs, next to a table of the words of the same text, as a schema of Tantivy gives each field an analyzer. Two arguments of `tokenize` make that possible ([Full-Text Search with FTS5](fts5.md#make-a-table)): `config`, which gives each table a configuration file of its own, and `query any`, with which a string of a query finds the documents with any of its tokens.

Two configurations make the pairs with IPADIC: [`resources/lindera-dependency-pairs.yml`](https://github.com/lindera/lindera-sqlite/blob/main/resources/lindera-dependency-pairs.yml), whose pairs are of the form `頭痛>治す`, and [`resources/lindera-dependency-pairs-particle.yml`](https://github.com/lindera/lindera-sqlite/blob/main/resources/lindera-dependency-pairs-particle.yml), whose pairs are of the form `頭痛/を>治す`. Each puts the token filter `japanese_dependency_pair` after `japanese_dependency`, and both name the embedded dictionary and the embedded model, so the extension has to be built with the two inside to run the statements below as they are ([Embedded Dictionaries](embedded_dictionaries.md)):

```sh
make build FEATURES=embed-ipadic,embed-dependency-ipadic
```

With the extension of a release, copy the files, and change their lines `dictionary:` and `model:` to the directories of a downloaded dictionary and model.

A table `docs` holds the text, and three tables of FTS5 index it (`content = 'docs'`), each with a configuration of its own; triggers keep them in step with `docs`. The relative paths hold from the root of the repository:

<!-- the statements of dependency_pair_indexes -->

```sql
CREATE TABLE docs (id INTEGER PRIMARY KEY, name TEXT, text TEXT);
CREATE VIRTUAL TABLE docs_words USING fts5(text, content = 'docs', content_rowid = 'id',
    tokenize = "lindera_tokenizer config 'resources/lindera.yml' query any");
CREATE VIRTUAL TABLE docs_pairs USING fts5(text, content = 'docs', content_rowid = 'id',
    tokenize = "lindera_tokenizer config 'resources/lindera-dependency-pairs.yml' query any");
CREATE VIRTUAL TABLE docs_particles USING fts5(text, content = 'docs', content_rowid = 'id',
    tokenize = "lindera_tokenizer config 'resources/lindera-dependency-pairs-particle.yml' query any");
CREATE TRIGGER docs_insert AFTER INSERT ON docs BEGIN
    INSERT INTO docs_words (rowid, text) VALUES (new.id, new.text);
    INSERT INTO docs_pairs (rowid, text) VALUES (new.id, new.text);
    INSERT INTO docs_particles (rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER docs_delete AFTER DELETE ON docs BEGIN
    INSERT INTO docs_words (docs_words, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO docs_pairs (docs_pairs, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO docs_particles (docs_particles, rowid, text) VALUES ('delete', old.id, old.text);
END;
CREATE TRIGGER docs_update AFTER UPDATE ON docs BEGIN
    INSERT INTO docs_words (docs_words, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO docs_pairs (docs_pairs, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO docs_particles (docs_particles, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO docs_words (rowid, text) VALUES (new.id, new.text);
    INSERT INTO docs_pairs (rowid, text) VALUES (new.id, new.text);
    INSERT INTO docs_particles (rowid, text) VALUES (new.id, new.text);
END;
```

<!-- end of the statements of dependency_pair_indexes -->

A query is a string of FTS5, `?1`: the text of the query whole, in double quotes, such as `"犬が人を噛んだ"`. Each table analyzes it with its own configuration, so the string is the words of the query in `docs_words`, and its pairs in `docs_pairs` and `docs_particles`. With `query any`, each table finds the documents with any of them. One statement adds the scores, the ones of the pairs with the particle twice:

<!-- the query of dependency_pair_indexes -->

```sql
WITH words AS (
         SELECT rowid AS id, -bm25(docs_words) AS score FROM docs_words WHERE docs_words MATCH ?1),
     pairs AS (
         SELECT rowid AS id, -bm25(docs_pairs) AS score FROM docs_pairs WHERE docs_pairs MATCH ?1),
     particles AS (
         SELECT rowid AS id, -bm25(docs_particles) AS score
         FROM docs_particles WHERE docs_particles MATCH ?1)
SELECT docs.name,
       docs.text,
       words.score AS words,
       coalesce(pairs.score, 0.0) AS pairs,
       coalesce(particles.score, 0.0) AS particles,
       words.score + coalesce(pairs.score, 0.0) + 2.0 * coalesce(particles.score, 0.0) AS total
FROM words
JOIN docs ON docs.id = words.id
LEFT JOIN pairs ON pairs.id = words.id
LEFT JOIN particles ON particles.id = words.id
ORDER BY total DESC, docs.id;
```

<!-- end of the query of dependency_pair_indexes -->

With the documents and the queries of the examples, [`examples/documents.tsv`](https://github.com/lindera/lindera-sqlite/blob/main/examples/documents.tsv) and [`examples/queries.tsv`](https://github.com/lindera/lindera-sqlite/blob/main/examples/queries.tsv), the test `dependency_pair_indexes` runs the statements and the query above, and prints:

<!-- the output of dependency_pair_indexes -->

```text
Q1 犬が人を噛んだ
   1.  5.21  A1 犬が人を噛んだ。  (words 0.64, pairs 0.88, particles 1.84)
   2.  5.21  A2 人を犬が噛んだ。  (words 0.64, pairs 0.88, particles 1.84)
   3.  3.96  A7 猫が人を噛んだ。  (words 0.57, pairs 0.66, particles 1.36)
   4.  3.33  A4 犬が噛んだ人が病院に運ばれた。  (words 0.55, pairs 0.50, particles 1.14)
   5.  1.52  A3 人が犬を噛んだ。  (words 0.64, pairs 0.88, particles 0.00)
   6.  1.41  A5 人が犬に噛まれた。  (words 0.53, pairs 0.88, particles 0.00)
   7.  0.96  A6 犬と遊んだ人が猫に噛まれた。  (words 0.47, pairs 0.50, particles 0.00)
   8.  0.49  A8 犬が吠えた。  (words 0.49, pairs 0.00, particles 0.00)
Q2 駅に近いホテル
   1.  6.38  B1 駅に近いホテルに泊まった。  (words 1.27, pairs 1.74, particles 1.69)
   2.  5.89  B2 そのホテルは駅に近い。  (words 1.27, pairs 1.25, particles 1.69)
   3.  5.74  B5 駅に近い公園で遊んだ。  (words 1.11, pairs 1.25, particles 1.69)
   4.  2.30  B3 駅から遠いが海に近いホテルだ。  (words 1.20, pairs 1.10, particles 0.00)
   5.  1.11  B4 駅の近くのホテルを探した。  (words 1.11, pairs 0.00, particles 0.00)
   6.  0.90  B6 ホテルの朝食がおいしい。  (words 0.90, pairs 0.00, particles 0.00)
Q3 頭痛を治す薬
   1.  6.38  C1 頭痛を治す薬を買った。  (words 1.27, pairs 1.74, particles 1.69)
   2.  6.03  C3 薬で頭痛を治した。  (words 1.19, pairs 1.46, particles 1.69)
   3.  5.89  C2 この薬は頭痛を治す。  (words 1.27, pairs 1.25, particles 1.69)
   4.  2.23  C4 頭痛は治さずに放置した。薬は嫌いだ。  (words 0.98, pairs 1.25, particles 0.00)
   5.  1.11  C6 頭痛に効く薬を探した。  (words 1.11, pairs 0.00, particles 0.00)
   6.  0.92  C5 この薬を飲むと頭痛になることがある。  (words 0.92, pairs 0.00, particles 0.00)
```

<!-- end of the output of dependency_pair_indexes -->

How to read it:

- Each query finds every document with any of its words, and the pairs only reorder them: Q1 finds the 8 documents of group A, and Q2 and Q3 the 6 of their groups.
- In Q1, A1 and A2 have both pairs with the particle of the query, `犬/が>噛む` and `人/を>噛む`, and come first. A3, where a man bites a dog, has the pairs without the particle, and none with it, and comes fifth.
- In Q2, B1 has the three pairs of the query. B5, 駅に近い公園で遊んだ, comes third with `駅/に>近い`, above B3, which has every word but none of the pairs with the particle.
- In Q3, C1, C3 and C2 have `頭痛/を>治す`. C4, which does not cure, has `頭痛>治す` and comes next.

Notes:

- With `query any`, FTS5 takes the tokens of a string as synonyms of one term: for its IDF, it counts the documents with any of them, and a document scores by how many of them it has, whichever they are. An OR of the bunsetsu of the query, as the example writes it, scores each word with an IDF of its own.
- The limits of the example hold: the passive (A5 has `犬/に>噛む`), the negation (C4), a pair that raises a document without a word of the query (B5, and A7 above A3), and other words of the same meaning (B4 and C6 have no pair of their queries).
- The weights of the statement, the pairs once and the pairs with a particle twice, order the documents of the example, whose groups are on different subjects. On JQaRA, whose candidates of a question are on its subject, nearly every candidate has a word of the question, so the words of `query any` score near 0, and no weight of the pairs helps ([Measuring the Weights](measuring_weights.md)). To rank documents on one subject, the example, with an OR of the bunsetsu and a constant for each pair, does better.
- The statements and the query give this output with SQLite 3.46.1 and with 3.55.0, the version that rusqlite bundles.
