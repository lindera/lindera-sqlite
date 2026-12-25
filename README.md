# Overview

lindera-sqlite is a C ABI library which exposes a [FTS5](https://www.sqlite.org/fts5.html) tokenizer function.

When used as a custom FTS5 tokenizer this enables application to support Chinese, Japanese and Korean in full-text search.

It is a loadable extension of SQLite, and a crate that an application in Rust links into its own binary with the SQLite of rusqlite ([Link into a Rust application](#link-into-a-rust-application)). It also runs in a browser, in the official build of SQLite for WebAssembly ([SQLite WASM](#sqlite-wasm)).

## Use a prebuilt extension

Every [release](https://github.com/lindera/lindera-sqlite/releases) after 7.4.2 has one archive for each platform, `lindera-sqlite-<target>-<tag>.zip`, which holds the shared library alone. The extension embeds no dictionary: [get a dictionary](#get-a-dictionary), and name it in a [configuration](#set-environment-variable-for-lindera-configuration). Then skip to [Load extension](#load-extension), using the path of the unpacked library. The archive for `wasm32-unknown-emscripten`, from 7.4.3 on, is the one for the browser: see [SQLite WASM](#sqlite-wasm).

The archives of the releases up to 7.4.2 have a dictionary inside the extension, and a `lindera.yml` that names it. To go from one of them to a later release, see [Move from an archive with a dictionary](#move-from-an-archive-with-a-dictionary).

## Build extension

```sh
% make build
```

`make build` builds the extension in `target/release`, as a release does, and `make debug` builds it in debug mode, in `target/debug`.

### Embed a dictionary

`FEATURES` builds the extension with dictionaries inside, which need no download:

```sh
% make build FEATURES=embed-ipadic
```

| Feature | Embedded dictionaries | Configuration |
| --- | --- | --- |
| `embed-ipadic` | Japanese (IPADIC) | `resources/lindera.yml` |
| `embed-ipadic-neologd` | Japanese (IPADIC NEologd) | None in `resources/` |
| `embed-unidic` | Japanese (UniDic) | `resources/lindera-unidic.yml` |
| `embed-jumandic` | Japanese (JUMAN) | `resources/lindera-jumandic.yml` |
| `embed-ko-dic` | Korean (ko-dic) | `resources/lindera-ko-dic.yml` |
| `embed-cc-cedict` | Chinese (CC-CEDICT) | `resources/lindera-cc-cedict.yml` |
| `embed-jieba` | Chinese (Jieba) | `resources/lindera-jieba.yml` |
| `embed-cjk` | Japanese (IPADIC) + Korean (ko-dic) + Chinese (Jieba) | One of the three, as a configuration selects one dictionary |

A configuration names an embedded dictionary with `embedded://`, such as `dictionary: "embedded://ipadic"`, in place of its directory. An extension without the feature fails to load such a file. `make debug` takes `FEATURES` too, and commas separate several features.

## Get a dictionary

Download a dictionary from the [release of Lindera](https://github.com/lindera/lindera/releases) of the same version as the extension, and unpack it. For IPADIC:

```sh
% curl -fsSL -O https://github.com/lindera/lindera/releases/download/v7.4.3/lindera-ipadic-7.4.3.zip
% unzip lindera-ipadic-7.4.3.zip
```

The archive unpacks into the directory `lindera-ipadic`. The release also has `lindera-unidic`, `lindera-jumandic` and `lindera-ipadic-neologd` for Japanese, `lindera-ko-dic` for Korean, and `lindera-cc-cedict` and `lindera-jieba` for Chinese.

## Set environment variable for Lindera configuration

[`resources/`](resources) has a configuration for each dictionary, with token filters made for its parts of speech, in the table [above](#embed-a-dictionary). They name the embedded dictionaries: with a downloaded one, copy the file, and change its line `dictionary:` to the directory:

```yaml
segmenter:
  mode: "normal"
  dictionary: "/path/to/lindera-ipadic"
```

A path that is not absolute is read from the working directory of the process that loads the extension. Name the file in `LINDERA_CONFIG_FILE`:

```sh
% export LINDERA_CONFIG_FILE=./lindera.yml
```

The former name of the variable, `LINDERA_CONFIG_PATH`, still works with Lindera 7, which prints a deprecation warning on standard error; Lindera 8 removes it.

A table whose `tokenize` has no argument `config` reads the file of the variable whenever a process opens it, to create it or to query it. Without the variable, such a table can be neither created nor queried: the statement fails with `error in tokenizer constructor` (`SQLITE_ERROR`), and the cause goes to the standard error of the process. Every process that opens the database has to name the same file, or a query is analyzed otherwise than the index was. The argument `config` of `tokenize` keeps the file in the schema of the table instead: see [Create table using FTS5 with Lindera tokenizer](#create-table-using-fts5-with-lindera-tokenizer).

## Then start SQLite

[`examples/cli`](examples/cli/README.md) has the steps from here to [Search data](#search-data) as a SQL file, with a configuration file for a downloaded dictionary, to run in the SQLite CLI.

```sh
% sqlite3 example.db
```

The SQLite CLI of macOS, `/usr/bin/sqlite3`, is built without the loading of extensions, and `.load` fails there with `Error: unknown command or invalid arguments:  "load"`. Start the one of Homebrew instead, which Homebrew does not put on the `PATH`:

```sh
% brew install sqlite
% "$(brew --prefix sqlite)/bin/sqlite3" example.db
```

## Load extension

```sql
sqlite> .load ./target/release/liblindera_sqlite lindera_fts5_tokenizer_init
```

The extension needs SQLite 3.20.0 or later, with FTS5, and refuses to load into an older one: it takes the API of FTS5 with `sqlite3_bind_pointer`, which SQLite 3.20.0 added.

## Create table using FTS5 with Lindera tokenizer

With the configuration file that `LINDERA_CONFIG_FILE` names:

```sql
sqlite> CREATE VIRTUAL TABLE example USING fts5(content, tokenize='lindera_tokenizer');
```

Or with a configuration file of the table's own, which needs no variable:

```sql
sqlite> CREATE VIRTUAL TABLE example USING fts5(content, tokenize = "lindera_tokenizer config 'lindera.yml'");
```

The value of `tokenize` is the name of the tokenizer, followed by its arguments:

| Argument | What it does |
| --- | --- |
| `config <path>` | The configuration file of the table, read from the working directory of the process when the path is relative. Without it, the file that `LINDERA_CONFIG_FILE` names |
| `query any` | A string of a query finds the documents with any of its tokens, in place of the phrase of them: its tokens go to one position, as synonyms of one another (see [Index dependency pairs](#index-dependency-pairs)) |

The value of `tokenize` is kept in the schema of the database, so a table is analyzed with the same configuration whenever it is opened, and a relative path has to hold from the working directory of every process that opens it. A wrong argument, or a configuration that does not load, fails `CREATE VIRTUAL TABLE` with `error in tokenizer constructor`: the cause goes to the standard error of the process.

## Insert data

```sql
sqlite> INSERT INTO example(content) VALUES ('Ｌｉｎｄｅｒａは形態素解析ｴﾝｼﾞﾝです。ユーザー辞書も利用可能です。');
```

## Search data

```sql
sqlite> SELECT * FROM example WHERE content MATCH 'Lindera' ORDER BY bm25(example) LIMIT 10;
```

## Move from an archive with a dictionary

The archives of the releases up to 7.4.2 have the dictionary inside the extension. To move from one of them to a later release:

1. Download the dictionary that the archive had, of the version of the new release ([Get a dictionary](#get-a-dictionary)). `lindera-sqlite-ipadic` had IPADIC, and the others the dictionary of their name; `lindera-sqlite`, with no dictionary in its name, had IPADIC, ko-dic and Jieba, and its `lindera.yml` names IPADIC.
2. Change the line `dictionary:` of the `lindera.yml` of the archive from `embedded://ipadic`, or that of its dictionary, to the directory of the downloaded one. Keep its filters.
3. Replace the shared library.

An index stays valid when the version of the dictionary and the filters are the same as those it was made with. When the new release is of another version of Lindera, the tokens can differ: rebuild the index, as below.

Or build the extension with the dictionary inside ([Embed a dictionary](#embed-a-dictionary)), and keep the `lindera.yml` as it is.

## Rebuild an index made with an earlier release

Release 7.2.0 changes which tokens two configurations remove: `resources/lindera.yml` (IPADIC, also in the archives with CJK dictionaries) removes opening brackets and conjunctive particles, such as て, で, が, ので and けれど, and `resources/lindera-unidic.yml` removes particles, punctuation and brackets, which it kept before. A query is tokenized with the new configuration, so a phrase query no longer matches text indexed with the earlier one. Rebuild such a table once, with the `rebuild` command of FTS5:

```sql
sqlite> INSERT INTO example(example) VALUES('rebuild');
```

## Use the dependency filter

Lindera has a token filter, `japanese_dependency`, that groups the tokens of a sentence into bunsetsu and writes on each token the bunsetsu it depends on. The extension has it by default, with the feature `dependency`, and reads its model from a file. The other features embed a model:

| Feature | Model |
| --- | --- |
| `dependency`, on by default | A model file, named by its path |
| `embed-dependency-ipadic` | Embedded, for IPADIC: `embedded://ipadic` |
| `embed-dependency-unidic` | Embedded, for UniDic: `embedded://unidic` |
| `embed-dependency-unidic-cwj` | Embedded, for UniDic CWJ: `embedded://unidic-cwj` |
| `embed-dependency-unidic-csj` | Embedded, for UniDic CSJ: `embedded://unidic-csj` |

The release of Lindera has the models as archives too, such as `lindera-dependency-ipadic-7.4.3.zip`, which unpacks into `lindera-dependency-ipadic/dependency.model`. None is published for the JUMAN dictionary.

The filter has to come first among the token filters of the configuration:

```yaml
token_filters:
  - kind: "japanese_dependency"
    args:
      model: "/path/to/lindera-dependency-ipadic/dependency.model"
  # The other token filters follow.
```

A path to a model file that is not absolute is read from the working directory of the process that loads the extension. With an embedded model, `model:` is `embedded://ipadic`, or that of the table. A build with none of the features, as an application that turns off the default features has it, fails to load a configuration that names the filter.

The filter adds, removes and rewrites no token, and FTS5 receives only the text and the offsets of each token, so the index and the results of a query are the same as without the filter. Indexing takes longer: Lindera measured about 5.2 µs more per token. See [the documentation of the filter](https://lindera.github.io/lindera/lindera-dependency/token_filter.html).

## Search with dependency pairs

The dependencies that the filter finds can rank the documents of a search: a document whose words relate as those of the query comes first. The dependencies cannot reach an index through `lindera_tokenizer`, so the examples call Lindera themselves to make pairs of words from them, such as `頭痛>治す` and `頭痛/を>治す` from 頭痛を治す, and keep the pairs in a table of their own. [`examples/README.md`](examples/README.md) lists the examples, and the README of each says how to run it, and shows its output and how to read it:

| Example | What it shows |
| --- | --- |
| [Search with dependency pairs](examples/rust/README.md) | In Rust, five ways to query the same index, three with the words alone and two with the pairs, with IPADIC and [with UniDic](examples/rust/README.md#with-unidic) |
| [Compare with vector search](examples/python/README.md) | In Python, the words and the pairs next to vector search with sqlite-vec, reciprocal rank fusion and a reranker |
| [Check the direction of a relation](examples/python/direction/README.md) | In Python, whether each way tells apart two documents that differ in the direction of a relation alone, on 300 groups of sentences |

Run the first one with IPADIC: build the extension with the dictionary, and run the example, whose package, `examples/rust`, has the dictionary and the model of the dependency filter as features of its own:

```sh
% make debug FEATURES=embed-ipadic
% LINDERA_SQLITE_LIB_DIR=$PWD/target/debug cargo run --manifest-path examples/rust/Cargo.toml --bin dependency_pairs --features=embed-ipadic,embed-dependency-ipadic
```

The extension itself can also index the pairs, without a table that the caller fills: see [Index dependency pairs](#index-dependency-pairs).

Another example is a web application: [Search Wikinews in a web application](examples/wikinews/README.md) indexes the articles of the Japanese Wikinews, and searches them from a browser by keywords, by vectors with sqlite-vec, and by the hybrid of the two. A switch turns the pairs on and off, which the extension indexes there.

### Measuring the weights

The weights of the way OR + pairs of [the example](examples/rust/README.md), 1 for a pair A and 0.05 for a pair B, are measured on [JQaRA](https://huggingface.co/datasets/hotchpotch/JQaRA), a set of Japanese quiz questions, each with candidate passages of Wikipedia judged relevant when they have the answer, as lindera-tantivy measures its own ([its section "Measuring the weights"](https://github.com/lindera/lindera-tantivy#measuring-the-weights)). The questions of JQaRA come from [JAQKET](https://sites.google.com/view/project-aio/dataset) (CC BY-SA 4.0), and its passages from Wikipedia (CC BY-SA 4.0 or GFDL), so it is downloaded to run the measurement, and is not in this repository. The program in [`eval/`](eval/src/main.rs), a Cargo project of its own that CI neither builds nor runs, measures them:

- As the evaluator of JQaRA does, it ranks the candidates of each question among themselves, each as its title and its text, in FTS5 tables of their own, with IPADIC: 1,667 questions with 100 candidates each in the split test, and 1,737 with 50 in the split dev.
- The words and the pairs are those of the example, made by the same code, the module `pairs` of the package of the examples, `examples/rust`: an OR of the bunsetsu of the question, scored by `-bm25()` with the configuration of the example, and the pairs A and B of the question that a candidate has. A candidate that the OR does not find ranks last, as the example does not find it. Candidates of the same score are in the order of a hash of their ID: JQaRA lists the relevant ones near the top.
- It compares four ways: the words alone; the words plus a constant for each pair, as the example; the words plus the BM25 of the pairs times a weight, from FTS5 tables of the pairs; and the words times 1 plus a weight for each pair.
- For each way, the weights for the pairs A and B with the best nDCG@10 on dev, each among six values, or eight for the constants, are measured on test. p is that of a paired randomization test of the nDCG@10 of each question against the words alone, with 10,000 rounds.
- The bunsetsu and the pairs come from the analysis of the dependencies of Lindera, so the numbers change with its version: the tables are those of Lindera 7.4.3. With 7.2.0, six of their rows differed. A half-width mark at the end of a question, such as the `?` of 何という?, was a bunsetsu of its own then, and the OR of the words found every candidate with it. Lindera 7.3.0 reads such a mark as the end of the bunsetsu before it ([its release notes](https://github.com/lindera/lindera/releases/tag/v7.3.0)).

| Way | Weights | nDCG@10 on dev | nDCG@10 on test | MRR@10 on test | p against the words alone |
| --- | --- | --- | --- | --- | --- |
| Words alone | - | 0.6879 | 0.4442 | 0.6870 | - |
| Words + constant per pair | A 1, B 0.05 | 0.6924 | 0.4489 | 0.7002 | 0.0036 |
| Words + weight × BM25 of the pairs | A 0.25, B 0 | 0.6915 | 0.4451 | 0.6918 | 0.5224 |
| Words × (1 + weight per pair) | A 0.25, B 0 | 0.6917 | 0.4491 | 0.7011 | 0.0024 |
| Words + constant per pair, the former weights of the example | A 1, B 2 | - | 0.4402 | 0.6958 | 0.1258 |

A constant for each pair, the simplest of the ways, raises nDCG@10 on test by 0.0047 over the words alone, and the words times 1 plus a weight for each pair do about as well. The pairs A do it: the pairs B add 0.05 to their pairs A with the constants, and nothing in the other ways. The former weights of the example, 1 and 2, lowered nDCG@10 by 0.0040, which the test does not tell from chance. With Tantivy, lindera-tantivy measures 0.25 for a pair A and 0.5 for a pair B: the engines score the words differently. The candidates of a question of JQaRA are on its subject, and FTS5 floors the IDF of a word that half of them or more have: of the candidates that the words find, 21% on dev and 25% on test score below 0.001 by the words, and among those, only the pairs raise one above another. The words alone give 0.4442, where lindera-tantivy measures 0.4848 with Tantivy. The relevant passages of JQaRA are those with the answer of a question, not those that state the relations of the question, so these numbers tell how much the pairs help to find the answers of quiz questions.

The program also measures the statement of the section [Index dependency pairs](#index-dependency-pairs), with its three tables and their configurations, all with `query any`, and the question whole as its string. A candidate that the table of the words does not find ranks last, as the statement keeps the documents of that table alone. The weights of the pairs and of the pairs with a particle each try the six values of the BM25 of the pairs above:

| Way | Weights | nDCG@10 on dev | nDCG@10 on test | MRR@10 on test | p against the words alone |
| --- | --- | --- | --- | --- | --- |
| Words alone, `query any` | - | 0.6018 | 0.2776 | 0.4534 | - |
| Words + weights × BM25 of the pairs, `query any` | pairs 0, with a particle 0 | 0.6018 | 0.2776 | 0.4534 | 1.0000 |
| Words + weights × BM25 of the pairs, `query any`, the former weights of the section | pairs 1, with a particle 2 | - | 0.2805 | 0.4428 | 0.5777 |

The statement ranks the candidates of JQaRA poorly, and the pairs do not help it: the weights best on dev are 0 for both, and those of the section, 1 and 2, raise nDCG@10 on test by 0.0029 alone, which the test does not tell from chance. With `query any`, the IDF of the words is that of the candidates with any word of the question, and nearly every candidate of a question has one: of the candidates that the words of the section find, 99.6% on dev and 99.9% on test score below 0.001 by the words. Its words alone give 0.2776, where the OR of the bunsetsu of the example gives 0.4442. The section keeps its weights, which order the documents of the example, whose groups are on different subjects; to rank documents on one subject, the example does better.

Run it from the root of the repository with the two files of JQaRA, and the extension built with IPADIC and its model of dependencies, which the tables of the pairs of the section need. It takes about a minute on a machine with 32 cores, once built:

```shell
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/dev-00000-of-00001.parquet
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/test-00000-of-00001.parquet
make build FEATURES=embed-ipadic,embed-dependency-ipadic
LINDERA_SQLITE_LIB_DIR=$PWD/target/release cargo run --release --manifest-path eval/Cargo.toml -- dev-00000-of-00001.parquet test-00000-of-00001.parquet
```

`make test-features` ([Test](#test)) runs the tests of the program, without the files of JQaRA. One of them computes the features of the documents of the example for its first query, and checks them against the outputs of the example and of [Index dependency pairs](#index-dependency-pairs).

## Index dependency pairs

The example of [Search with dependency pairs](examples/rust/README.md) makes the pairs itself, and keeps them in a plain table. The extension can also index them, in a table of FTS5 for each form of the pairs, next to a table of the words of the same text, as a schema of Tantivy gives each field an analyzer. Two arguments of `tokenize` make that possible ([Create table using FTS5 with Lindera tokenizer](#create-table-using-fts5-with-lindera-tokenizer)): `config`, which gives each table a configuration file of its own, and `query any`, with which a string of a query finds the documents with any of its tokens.

Two configurations make the pairs with IPADIC: [`resources/lindera-dependency-pairs.yml`](resources/lindera-dependency-pairs.yml), whose pairs are of the form `頭痛>治す`, and [`resources/lindera-dependency-pairs-particle.yml`](resources/lindera-dependency-pairs-particle.yml), whose pairs are of the form `頭痛/を>治す`. Each puts the token filter `japanese_dependency_pair` after `japanese_dependency`, and both name the embedded dictionary and the embedded model, so the extension has to be built with the two inside to run the statements below as they are:

```sh
% make build FEATURES=embed-ipadic,embed-dependency-ipadic
```

A table `docs` holds the text, and three tables of FTS5 index it (`content = 'docs'`), each with a configuration of its own; triggers keep them in step with `docs`. The relative paths hold from the root of this repository:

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

With the documents and the queries of the example, the test `dependency_pair_indexes` runs the statements and the query above, and prints:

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
- The weights of the statement, the pairs once and the pairs with a particle twice, order the documents of the example, whose groups are on different subjects. On JQaRA, whose candidates of a question are on its subject, nearly every candidate has a word of the question, so the words of `query any` score near 0, and no weight of the pairs helps ([Measuring the weights](#measuring-the-weights)). To rank documents on one subject, the example, with an OR of the bunsetsu and a constant for each pair, does better.
- The statements and the query give this output with SQLite 3.46.1 and with 3.55.0, the version that rusqlite bundles.

## Link into a Rust application

An application in Rust can link lindera-sqlite into its own binary, with the SQLite that rusqlite bundles, in place of loading the extension from a file. It turns off the default features of lindera-sqlite, which make the loadable extension, and registers the tokenizer with a tokenizer of Lindera that it makes in code, with no configuration file. lindera-sqlite has the functions from 7.4.1.

```toml
[dependencies]
lindera = "7.4"
lindera-sqlite = { version = "7.4.3", default-features = false, features = ["embed-ipadic"] }
rusqlite = { version = "0.44", features = ["bundled"] }
```

`register_tokenizer` registers `lindera_tokenizer` on one connection:

```rust
use lindera::analysis::tokenizer::Tokenizer;
use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use rusqlite::Connection;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dictionary = load_dictionary("embedded://ipadic")?;
    let tokenizer = Tokenizer::new(Segmenter::new(Mode::Normal, dictionary, None));

    let connection = Connection::open_in_memory()?;
    // SAFETY: the handle is the one of an open connection of the SQLite that rusqlite bundles.
    unsafe { lindera_sqlite::register_tokenizer(connection.handle().cast(), tokenizer) }
        .map_err(|code| format!("the tokenizer did not register: {code}"))?;

    connection.execute_batch(
        "CREATE VIRTUAL TABLE example USING fts5(content, tokenize = 'lindera_tokenizer');
         INSERT INTO example (content) VALUES ('日本語の全文検索');",
    )?;
    let content: String = connection.query_row(
        "SELECT content FROM example WHERE example MATCH '検索'",
        [],
        |row| row.get(0),
    )?;
    println!("{content}");
    Ok(())
}
```

`register_auto_extension` registers it, with `sqlite3_auto_extension`, on every connection that the process opens after the call:

```rust
lindera_sqlite::register_auto_extension(tokenizer)
    .map_err(|code| format!("the tokenizer did not register: {code}"))?;

// Every connection opened from here on has lindera_tokenizer.
let connection = Connection::open_in_memory()?;
```

Both print `日本語の全文検索`, and the binary needs no shared library of SQLite or of lindera-sqlite.

- A table of `lindera_tokenizer` takes a clone of the registered tokenizer, which shares its dictionary, and does not read `LINDERA_CONFIG_FILE`. The arguments of `tokenize` work as with the extension: `config <path>` gives a table the configuration of the file in place of the registered tokenizer, and `query any` is the same.
- A second call of `register_auto_extension` takes the place of the tokenizer for the connections opened after it. A connection opened before the first call does not have the tokenizer.
- The index of a table in a database file is made with the registered tokenizer, so every process that opens the file has to register the same tokenizer, as every process that loads the extension has to name the same configuration.
- The tokenizer can have the character filters and token filters of a configuration: the `TokenizerBuilder` of Lindera makes one from a configuration in code, and `lindera_sqlite::load_tokenizer_from` from a file.
- The functions return the result code of SQLite when the registration fails, such as `SQLITE_MISUSE` for a null connection or an SQLite older than 3.20.0.
- The application uses the same Lindera 7 as lindera-sqlite, so that the `Tokenizer` it makes is the type that the functions take, and a rusqlite of the libsqlite3-sys of lindera-sqlite, 0.41, as rusqlite 0.44 is: Cargo links one libsqlite3-sys into a build, and fails to resolve the dependencies of an application with another. lindera-sqlite 7.4.1 is on libsqlite3-sys 0.40, as rusqlite 0.43 is, and Cargo picks it for an application on rusqlite 0.43.
- With the default features of lindera-sqlite left on, they turn on the feature `loadable_extension` of libsqlite3-sys for the whole build, and rusqlite does not compile: `error[E0308]: mismatched types` in `rusqlite-0.44.0/src/auto_extension.rs`.

## SQLite WASM

The extension also runs in a browser, in [SQLite WASM](https://sqlite.org/wasm), the official build of SQLite for WebAssembly, which is `@sqlite.org/sqlite-wasm` on npm. The package `lindera-sqlite-wasm` on npm, from 7.4.3 on, has the extension, `lindera_sqlite.wasm`, and the script that loads it, `lindera_sqlite.js`, as SQLite WASM has no `load_extension()`. SQLite WASM itself stays as it is.

### Run the example

[`examples/wasm`](examples/wasm) is a page that splits text into tokens and searches it with FTS5, in the browser alone. Besides Rust, it needs [Emscripten](https://emscripten.org/docs/getting_started/downloads.html) 6.0.9, with `emcc` on the `PATH`, and Node.js 22.12 or later:

```sh
% rustup target add wasm32-unknown-emscripten
% make wasm
% npm ci --prefix examples/wasm
% npm start --prefix examples/wasm
```

Open <http://localhost:8080>. The page downloads IPADIC from the Lindera release once, and keeps it in the browser.

`make wasm` builds the package `lindera-sqlite-wasm` in `target/wasm`, for which it also needs `jq`, and takes `FEATURES` as `make build` does. To run the example with a package that is built already, which needs neither Rust nor Emscripten, name its directory, such as `node_modules/lindera-sqlite-wasm`, in `LINDERA_EXTENSION`.

### Use it in an application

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

`/lindera/lindera.yml` is what `LINDERA_CONFIG_FILE` names elsewhere, and the option `configFile` of `loadLindera` changes it. A table can name another file with [`config`](#create-table-using-fts5-with-lindera-tokenizer). A user dictionary and the model of `japanese_dependency` are files to give in the same way.

[`examples/wasm/src/database.js`](examples/wasm/src/database.js) also downloads and unpacks a dictionary, and keeps it in the [origin private file system](https://developer.mozilla.org/en-US/docs/Web/API/File_System_API/Origin_private_file_system) (OPFS) of the browser, so that it is downloaded once. The releases on GitHub do not allow a page of another site to read their files (CORS), so host the dictionary yourself.

Keep in mind:

- The files given to the extension are in memory only, so give them each time the page loads, before it opens a database whose tables use them. The database itself can be in OPFS, as SQLite WASM has it
- A dictionary takes memory twice, in the files and in SQLite WASM, whatever the number of the tables that use it. Once a table is open, `files.remove(path)` lets go of the files, and a table opened later needs them again
- When SQLite says `error in tokenizer constructor`, the cause, such as a file that is missing, is on the console, or goes to the function in the option `onMessage`
- SQLite has no interface for this way to load an extension, so a new version of SQLite WASM can stop it from working. It is tested with 3.44.2 and 3.55.0, in Chrome only, and does not support the build of SQLite WASM for 64 bits

## Test

Run the unit tests of the crate and those of the library of the examples in Rust, which reads their documents and queries, and load the built extension into SQLite to index and search with it:

```sh
% make test
% make e2e
```

`make e2e` builds the extension in debug mode, in `target/debug`, and runs `make test_debug` on it, with IPADIC and the model of the dependency filter for it, which it downloads from the release of Lindera into `.tmp`. It then links lindera-sqlite into the process of the tests, registers the tokenizer, which they make in code, and indexes and searches with it, without `LINDERA_CONFIG_FILE` ([Link into a Rust application](#link-into-a-rust-application)). Run the same tests, with the extension built in release mode, in `target/release`, with:

```sh
% make e2e-release
```

`make test_debug` and `make test_release` run the tests on the extension that the last build left in `target/debug` and in `target/release`, without building it. They read the dictionary from its files, so the extension can have any `FEATURES`.

The tests of the UniDic and JUMAN configurations and of the dependency filter are behind the features they need. Run them, with the test of the IPADIC configuration, with:

```sh
% make test-features
```

It also builds the extension with those features, in `target/debug`, and runs on it the example of [Search with dependency pairs](examples/rust/README.md) with IPADIC, whose output it compares with the one that `examples/rust/README.md` shows, and the statements and the query of [Index dependency pairs](#index-dependency-pairs), whose output it compares with the one above. Last, it runs the tests of `eval`, the program of [Measuring the weights](#measuring-the-weights), on that build.

Build the extension for SQLite WASM, and test it and [its example](#run-the-example) in Chrome, which has to be installed, with:

```sh
% make test-wasm
```

It compares the tokens with those of the native extension, which it builds in `target/release`. It runs on Linux and macOS, and needs what the example does, but Node.js 24.

## Lint

Check the format of the four packages of the repository, the root, `e2e`, `examples/rust` and `eval`, run clippy on all targets of the root with the features of `make test` and without the loadable extension, and of `e2e`, `examples/rust` and `eval`, then on the root with the features of `make test-features`, and check the documentation with rustdoc, with and without the loadable extension, all with warnings as errors, as CI does:

```sh
% make check-format
% make lint
% make lint-features
% make check-docs
```

The root, `e2e`, `examples/rust` and `eval` each have a `Cargo.lock`, which the repository tracks. The lint and test targets of the root and of `examples/rust`, which use no other package of the repository by path, `make check-docs` included, run cargo with `--locked`: they build with the versions in `Cargo.lock`, and stop, rather than update it, when `Cargo.toml` needs other versions.
