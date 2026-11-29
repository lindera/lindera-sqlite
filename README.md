# Overview

lindera-sqlite is a C ABI library which exposes a [FTS5](https://www.sqlite.org/fts5.html) tokenizer function.

When used as a custom FTS5 tokenizer this enables application to support Chinese, Japanese and Korean in full-text search.

## Use a prebuilt extension

Every [release](https://github.com/lindera/lindera-sqlite/releases) publishes a per-platform, per-dictionary archive containing the shared library and a `lindera.yml` matching the dictionary that archive embedded. Unpack it and point `LINDERA_CONFIG_FILE` at that file:

```sh
% unzip lindera-sqlite-x86_64-unknown-linux-gnu-v7.1.0.zip
% export LINDERA_CONFIG_FILE=./lindera.yml
```

Then skip to [Load extension](#load-extension), using the unpacked library path.

## Build extension

```sh
% cargo build --features=embed-cjk
```

Each `embed-*` feature embeds a different set of dictionaries into the built extension:

| Feature | Embedded dictionaries |
| --- | --- |
| `embed-ipadic` | Japanese (IPADIC) |
| `embed-ipadic-neologd` | Japanese (IPADIC NEologd) |
| `embed-unidic` | Japanese (UniDic) |
| `embed-jumandic` | Japanese (JUMAN) |
| `embed-ko-dic` | Korean (ko-dic) |
| `embed-cc-cedict` | Chinese (CC-CEDICT) |
| `embed-jieba` | Chinese (Jieba) |
| `embed-cjk` | Japanese (IPADIC) + Korean (ko-dic) + Chinese (Jieba) |

## Set enviromment variable for Lindera configuration

When building from source, use the config in `resources/` matching the feature you built. `resources/lindera.yml` is the IPADIC one, used by `embed-ipadic` and `embed-cjk`:

```sh
% export LINDERA_CONFIG_FILE=./resources/lindera.yml
```

| Feature | Configuration |
| --- | --- |
| `embed-ipadic`, `embed-cjk` | `resources/lindera.yml` |
| `embed-unidic` | `resources/lindera-unidic.yml` |
| `embed-jumandic` | `resources/lindera-jumandic.yml` |
| `embed-ko-dic` | `resources/lindera-ko-dic.yml` |
| `embed-cc-cedict` | `resources/lindera-cc-cedict.yml` |
| `embed-jieba` | `resources/lindera-jieba.yml` |

`embed-cjk` embeds three dictionaries, but a configuration selects one; edit the `dictionary:` line to use ko-dic or Jieba instead.

The former name of the variable, `LINDERA_CONFIG_PATH`, still works with Lindera 7, which prints a deprecation warning on standard error; Lindera 8 removes it.

## Then start SQLite

```sh
% sqlite3 example.db
```

## Load extension

```sql
sqlite> .load ./target/debug/liblindera_sqlite lindera_fts5_tokenizer_init
```

## Create table using FTS5 with Lindera tokenizer

```sql
sqlite> CREATE VIRTUAL TABLE example USING fts5(content, tokenize='lindera_tokenizer');
```

## Insert data

```sql
sqlite> INSERT INTO example(content) VALUES ("Ｌｉｎｄｅｒａは形態素解析ｴﾝｼﾞﾝです。ユーザー辞書も利用可能です。");
```

## Search data

```sql
sqlite> SELECT * FROM example WHERE content MATCH "Lindera" ORDER BY bm25(example) LIMIT 10;
```

## Rebuild an index made with an earlier release

Release 7.1.0 changes which tokens two configurations remove: `resources/lindera.yml` (IPADIC, also in the CJK archives) removes opening brackets, and `resources/lindera-unidic.yml` removes particles, punctuation and brackets, which it kept before. A query is tokenized with the new configuration, so a phrase query no longer matches text indexed with the earlier one. Rebuild such a table once, with the `rebuild` command of FTS5:

```sql
sqlite> INSERT INTO example(example) VALUES('rebuild');
```

## Use the dependency filter

Lindera has a token filter, `japanese_dependency`, that groups the tokens of a sentence into bunsetsu and writes on each token the bunsetsu it depends on. A build has it with one of these features:

| Feature | Model |
| --- | --- |
| `dependency` | A model file, named by its path |
| `embed-dependency-ipadic` | Embedded, for IPADIC: `embedded://ipadic` |
| `embed-dependency-unidic` | Embedded, for UniDic: `embedded://unidic` |
| `embed-dependency-unidic-cwj` | Embedded, for UniDic CWJ: `embedded://unidic-cwj` |
| `embed-dependency-unidic-csj` | Embedded, for UniDic CSJ: `embedded://unidic-csj` |

No model is published for the JUMAN dictionary. The filter has to come first among the token filters of the configuration:

```yaml
token_filters:
  - kind: "japanese_dependency"
    args:
      model: "embedded://ipadic"
  # The other token filters follow.
```

A path to a model file that is not absolute is read from the working directory of the process that loads the extension. A build without one of the features fails to load a configuration that names the filter.

The filter adds, removes and rewrites no token, and FTS5 receives only the text and the offsets of each token, so the index and the results of a query are the same as without the filter. Indexing takes longer: Lindera measured about 5.2 µs more per token. See [the documentation of the filter](https://lindera.github.io/lindera/lindera-dependency/token_filter.html).

## Test

Run the unit tests, and load the built extension into SQLite to index and search with it:

```sh
% make test
% make e2e
```

The tests of the UniDic and JUMAN configurations and of the dependency filter are behind the features they need. Run them, with the test of the IPADIC configuration, with:

```sh
% make test-features
```

## Lint

Run clippy on all targets, with the features of `make test` and then with those of `make test-features`, and check the documentation with rustdoc, all with warnings as errors, as CI does:

```sh
% make lint
% make lint-features
% make check-docs
```
