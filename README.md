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

Release 7.1.0 changes which tokens two configurations remove: `resources/lindera.yml` (IPADIC, also in the CJK archives) removes opening brackets and conjunctive particles, such as て, で, が, ので and けれど, and `resources/lindera-unidic.yml` removes particles, punctuation and brackets, which it kept before. A query is tokenized with the new configuration, so a phrase query no longer matches text indexed with the earlier one. Rebuild such a table once, with the `rebuild` command of FTS5:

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

## Search with dependency pairs

[`e2e/examples/dependency_pairs/main.rs`](e2e/examples/dependency_pairs/main.rs) uses the filter in search. It is [the example of lindera-tantivy](https://github.com/lindera/lindera-tantivy/blob/main/examples/dependency_pairs.rs), with the same documents and queries, on SQLite. The dependencies cannot reach an index through `lindera_tokenizer`, so the example calls Lindera itself to make pairs of words from the dependencies, and keeps them in a table of their own. It runs with IPADIC, and with UniDic when its first argument is `unidic` ([With UniDic](#with-unidic)). Its tables are:

- `docs`: the text, in FTS5 with `lindera_tokenizer`. Before it loads the extension, the example sets `LINDERA_CONFIG_FILE` to [`e2e/examples/dependency_pairs/ipadic.yml`](e2e/examples/dependency_pairs/ipadic.yml), which keeps the base forms of the nouns, the verbs and the adjectives.
- `doc_pairs`: the pairs of each document, one per row, in a plain table. Each bunsetsu that depends on another gives A, `<word>><head word>`, and B, `<word>/<particle>><head word>`, from the base form of the head word of each bunsetsu and the particle of the first one: 頭痛を治す gives `頭痛>治す` and `頭痛/を>治す`.

A query finds the documents by its words, with `bm25()` on `docs`, and adds 1.0 to the score of a document for each pair A of the query that the document has, and 2.0 for each pair B. The pairs reorder the documents that have the words, and add no document. With the pairs of the query in a table `query_pairs (pair, kind, weight)`, one statement ranks the documents:

```sql
WITH boosts AS (
    SELECT doc_pairs.doc AS doc,
           sum(query_pairs.weight) AS boost,
           group_concat(query_pairs.pair, ' ' ORDER BY query_pairs.kind, query_pairs.pair)
               AS matched
    FROM query_pairs JOIN doc_pairs ON doc_pairs.pair = query_pairs.pair
    GROUP BY doc_pairs.doc
)
SELECT docs.name,
       -bm25(docs) AS by_words,
       -bm25(docs) + coalesce(boosts.boost, 0.0) AS with_pairs,
       coalesce(boosts.matched, '') AS matched
FROM docs LEFT JOIN boosts ON boosts.doc = docs.rowid
WHERE docs MATCH ?1
ORDER BY with_pairs DESC, docs.rowid
```

`bm25()` is lower for a better match, hence the minus. FTS5 analyzes each string of a MATCH with the tokenizer of the table, and a base form alone can be analyzed as another word: 嫌い, the base form of 嫌いだ, gives 嫌う when it stands alone. So `?1` is made of the bunsetsu of the query as they are written, each in double quotes, and not of its words: `"犬が" OR "人を" OR "噛んだ" OR "事件。"`. A bunsetsu of two words, such as 市販薬の, is a phrase: it finds the documents that have the two words next to each other, as 市販の薬 does, whose の the configuration drops. The example adds 。 to a query that does not end with one: Lindera 7.1.0 joins a noun at the end of a text to the bunsetsu before it ([lindera/lindera#1499](https://github.com/lindera/lindera/issues/1499)), so 犬が人を噛んだ事件 has the bunsetsu 噛んだ事件 and no pair with 噛む.

Run it with IPADIC. The target builds the extension with `embed-ipadic`, and the example with the features `embed-ipadic` and `embed-dependency-ipadic` of the package `e2e`:

```sh
% make dependency-pairs
```

<!-- the output of dependency_pairs -->

```text
## Documents
A1 散歩中の犬が通行人を噛んだ。
   bunsetsu: 散歩中の→犬が  犬が→噛んだ。  通行人を→噛んだ。  噛んだ。→(root)
   A: 中>犬 犬>噛む 通行人>噛む
   B: 中/の>犬 犬/が>噛む 通行人/を>噛む
A2 男が警察犬を噛んで逮捕された。
   bunsetsu: 男が→噛んで  警察犬を→噛んで  噛んで→逮捕された。  逮捕された。→(root)
   A: 噛む>逮捕 犬>噛む 男>噛む
   B: 噛む/で>逮捕 犬/を>噛む 男/が>噛む
A3 人が犬を噛むとニュースになる。
   bunsetsu: 人が→噛むと  犬を→噛むと  噛むと→なる。  ニュースに→なる。  なる。→(root)
   A: ニュース>なる 人>噛む 噛む>なる 犬>噛む
   B: ニュース/に>なる 人/が>噛む 噛む/と>なる 犬/を>噛む
A4 犬に噛まれた人が病院に運ばれた。
   bunsetsu: 犬に→噛まれた  噛まれた→人が  人が→運ばれた。  病院に→運ばれた。  運ばれた。→(root)
   A: 人>運ぶ 噛む>人 犬>噛む 病院>運ぶ
   B: 人/が>運ぶ 犬/に>噛む 病院/に>運ぶ
B1 安いホテルが駅の近くに多い。
   bunsetsu: 安い→ホテルが  ホテルが→多い。  駅の→近くに  近くに→多い。  多い。→(root)
   A: ホテル>多い 安い>ホテル 近く>多い 駅>近く
   B: ホテル/が>多い 近く/に>多い 駅/の>近く
B2 駅の近くの安い居酒屋とホテルを紹介する。
   bunsetsu: 駅の→近くの  近くの→居酒屋と  安い→居酒屋と  居酒屋と→紹介する。  ホテルを→紹介する。  紹介する。→(root)
   A: ホテル>紹介 安い>居酒屋 居酒屋>紹介 近く>居酒屋 駅>近く
   B: ホテル/を>紹介 居酒屋/と>紹介 近く/の>居酒屋 駅/の>近く
B3 ホテルは高いが、朝食は安い。
   bunsetsu: ホテルは→高いが、  高いが、→安い。  朝食は→安い。  安い。→(root)
   A: ホテル>高い 朝食>安い 高い>安い
   B: ホテル/は>高い 朝食/は>安い 高い/が>安い
C1 この薬は頭痛を治す効果がある。
   bunsetsu: この→薬は  薬は→ある。  頭痛を→治す  治す→効果が  効果が→ある。  ある。→(root)
   A: この>薬 効果>ある 治す>効果 薬>ある 頭痛>治す
   B: 効果/が>ある 薬/は>ある 頭痛/を>治す
C2 頭痛を素早く治す市販薬の選び方を解説する。
   bunsetsu: 頭痛を→治す  素早く→治す  治す→市販薬の  市販薬の→選び方を  選び方を→解説する。  解説する。→(root)
   A: 治す>薬 素早い>治す 薬>選び方 選び方>解説 頭痛>治す
   B: 薬/の>選び方 選び方/を>解説 頭痛/を>治す
C3 この薬を飲むと頭痛になることがある。
   bunsetsu: この→薬を  薬を→飲むと  飲むと→なることがある。  頭痛に→なることがある。  なることがある。→(root)
   A: この>薬 薬>飲む 頭痛>なる 飲む>なる
   B: 薬/を>飲む 頭痛/に>なる 飲む/と>なる
C4 頭痛は治さずに放置した。薬は嫌いだ。
   bunsetsu: 頭痛は→治さずに  治さずに→放置した。  放置した。→(root)  薬は→嫌いだ。  嫌いだ。→(root)
   A: 治す>放置 薬>嫌い 頭痛>治す
   B: 治す/に>放置 薬/は>嫌い 頭痛/は>治す

## Queries
Q1 犬が人を噛んだ事件。
   bunsetsu: 犬が→噛んだ  人を→噛んだ  噛んだ→事件。  事件。→(root)
   words: 犬 人 噛む 事件
   match: "犬が" OR "人を" OR "噛んだ" OR "事件。"
   A: 人>噛む 噛む>事件 犬>噛む
   B: 人/を>噛む 犬/が>噛む
   by the words    with the pairs
   1. A3  2.51    1. A3  4.51  人>噛む 犬>噛む
   2. A4  2.19    2. A1  4.09  犬>噛む 犬/が>噛む
   3. A1  1.09    3. A4  3.19  犬>噛む
   4. A2  0.95    4. A2  1.95  犬>噛む
Q2 駅に近い安いホテル。
   bunsetsu: 駅に→近い  近い→ホテル。  安い→ホテル。  ホテル。→(root)
   words: 駅 近い 安い ホテル
   match: "駅に" OR "近い" OR "安い" OR "ホテル。"
   A: 安い>ホテル 近い>ホテル 駅>近い
   B: 駅/に>近い
   by the words    with the pairs
   1. B1  3.32    1. B1  4.32  安い>ホテル
   2. B2  2.89    2. B2  2.89
   3. B3  2.04    3. B3  2.04
Q3 頭痛を治す薬。
   bunsetsu: 頭痛を→治す  治す→薬。  薬。→(root)
   words: 頭痛 治す 薬
   match: "頭痛を" OR "治す" OR "薬。"
   A: 治す>薬 頭痛>治す
   B: 頭痛/を>治す
   by the words    with the pairs
   1. C1  2.04    1. C2  5.67  治す>薬 頭痛>治す 頭痛/を>治す
   2. C4  1.90    2. C1  5.04  頭痛>治す 頭痛/を>治す
   3. C2  1.67    3. C4  2.90  頭痛>治す
   4. C3  1.02    4. C3  1.02
```

<!-- end of the output of dependency_pairs -->

How to read it:

- Q3 is the case the pairs are for. C2, 頭痛を素早く治す市販薬の選び方を解説する, is third by the words and first with the pairs `治す>薬`, `頭痛>治す` and `頭痛/を>治す`. C3, この薬を飲むと頭痛になることがある, has the words and none of the pairs.
- Q1 shows that A does not tell the roles apart. A3, 人が犬を噛むとニュースになる, where a man bites a dog, stays first with the two pairs A `人>噛む` and `犬>噛む`, and no pair B. A1, where a dog bites a passer-by, rises from third to second with `犬>噛む` and `犬/が>噛む`. This is why B weighs more than A.
- Q2 is a query where the pairs do not help. Only B1 gets a pair, `安い>ホテル`, and it is first by the words already. The query has 近い, an adjective, and the documents have 近く, a noun.

In each ranking, the documents are in the same order as in the example of lindera-tantivy, and the scores are lower. The IDF of `bm25()` of FTS5 is `log((N - n + 0.5) / (n + 0.5))`, for N documents of which n have the word, where Tantivy has `ln(1 + (N - n + 0.5) / (n + 0.5))`, so the constants of the pairs weigh more here. FTS5 floors the IDF at 1e-6 for a word that half of the documents or more have, and no word of these documents is one.

The limits, as the output shows them:

- The head word of a compound is its last word: 警察犬 gives 犬 (A2), and 市販薬 gives 薬 (C2).
- A relative clause and the passive do not give the pair of the subject or the object: 噛まれた人 gives `噛む>人`, and 犬に噛まれた gives `犬/に>噛む` (A4).
- Negation is not told apart: 頭痛は治さずに gives `頭痛>治す` (C4), which Q3 boosts.
- Coordination is not either: in 安い居酒屋とホテル, 安い depends on 居酒屋 only (B2).
- A relation of two steps is not a pair: 駅の近くに多い gives `駅>近く` and `近く>多い` (B1), and no pair of 駅 and 多い.
- Paraphrases do not match: 通行人 in A1 is not 人 in Q1.
- The analysis is not always right: finding the bunsetsu from the morphemes, the model for IPADIC gives the right head for 84.47% to 86.19% of them (the section "Accuracy" of the [parsing docs of Lindera](https://github.com/lindera/lindera/blob/v7.1.0/docs/src/lindera-dependency/parsing.md#accuracy)).

How the extension itself could index the pairs, without a table that the caller fills, is the subject of [Issue #49](https://github.com/lindera/lindera-sqlite/issues/49).

### With UniDic

```sh
% make dependency-pairs DICTIONARY=unidic
```

The configuration for UniDic, [`unidic.yml`](e2e/examples/dependency_pairs/unidic.yml), also keeps 代名詞, 形状詞 and 接尾辞, which UniDic gives a first level of their own to, and which IPADIC tags under the nouns, the verbs and the adjectives. The pairs of the documents are those of IPADIC but in two documents. UniDic cuts 通行人 into 通行 and 人, and 選び方 into 選び and 方, and the head word of a bunsetsu is its last word:

- A1 has `人>噛む` and `人/を>噛む` in place of `通行人>噛む` and `通行人/を>噛む`.
- C2 has `薬>方`, `方>解説`, `薬/の>方` and `方/を>解説` in place of `薬>選び方`, `選び方>解説`, `薬/の>選び方` and `選び方/を>解説`.

The part of the output on the queries:

```text
## Queries
Q1 犬が人を噛んだ事件。
   bunsetsu: 犬が→噛んだ  人を→噛んだ  噛んだ→事件。  事件。→(root)
   words: 犬 人 噛む 事件
   match: "犬が" OR "人を" OR "噛んだ" OR "事件。"
   A: 人>噛む 噛む>事件 犬>噛む
   B: 人/を>噛む 犬/が>噛む
   by the words    with the pairs
   1. A3  2.03    1. A1  7.88  人>噛む 犬>噛む 人/を>噛む 犬/が>噛む
   2. A4  2.03    2. A3  4.03  人>噛む 犬>噛む
   3. A1  1.88    3. A4  3.03  犬>噛む
   4. A2  1.01    4. A2  2.01  犬>噛む
Q2 駅に近い安いホテル。
   bunsetsu: 駅に→近い  近い→安い  安い→ホテル。  ホテル。→(root)
   words: 駅 近い 安い ホテル
   match: "駅に" OR "近い" OR "安い" OR "ホテル。"
   A: 安い>ホテル 近い>安い 駅>近い
   B: 駅/に>近い
   by the words    with the pairs
   1. B1  3.30    1. B1  4.30  安い>ホテル
   2. B2  2.87    2. B2  2.87
   3. B3  2.03    3. B3  2.03
Q3 頭痛を治す薬。
   bunsetsu: 頭痛を→治す  治す→薬。  薬。→(root)
   words: 頭痛 治す 薬
   match: "頭痛を" OR "治す" OR "薬。"
   A: 治す>薬 頭痛>治す
   B: 頭痛/を>治す
   by the words    with the pairs
   1. C1  2.03    1. C2  5.56  治す>薬 頭痛>治す 頭痛/を>治す
   2. C4  1.88    2. C1  5.03  頭痛>治す 頭痛/を>治す
   3. C2  1.56    3. C4  2.88  頭痛>治す
   4. C3  1.01    4. C3  1.01
```

How it differs from IPADIC:

- In Q1, A1, where a dog bites a passer-by, is first with four of the pairs of the query, as 人 is the head word of 通行人. With IPADIC, A3, where a man bites a dog, stays first.
- By the words, A3 and A4 have the same score in Q1, and are in the order they were added: the statement orders the documents of the same score by `docs.rowid`.
- In Q2, 近い depends on 安い rather than on ホテル, so the query has `近い>安い` in place of `近い>ホテル`. B1 still gets `安い>ホテル` only.

Finding the bunsetsu from the morphemes, the model for `unidic` gives the right head for 84.88% to 85.93% of them, about as the model for IPADIC does (the section "With UniDic" of the [parsing docs of Lindera](https://github.com/lindera/lindera/blob/v7.1.0/docs/src/lindera-dependency/parsing.md#with-unidic)).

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

Compare the output of the example of [Search with dependency pairs](#search-with-dependency-pairs), with IPADIC, with the one above. The extension in `target/debug` has to be built with `embed-ipadic`, as `make dependency-pairs` builds it:

```sh
% make check-dependency-pairs
```

## Lint

Run clippy on all targets, with the features of `make test` and then with those of `make test-features`, and on the package `e2e` with its example, and check the documentation with rustdoc, all with warnings as errors, as CI does:

```sh
% make lint
% make lint-features
% make lint-e2e
% make check-docs
```
