# Overview

lindera-sqlite is a C ABI library which exposes a [FTS5](https://www.sqlite.org/fts5.html) tokenizer function.

When used as a custom FTS5 tokenizer this enables application to support Chinese, Japanese and Korean in full-text search.

## Use a prebuilt extension

Every [release](https://github.com/lindera/lindera-sqlite/releases) publishes a per-platform, per-dictionary archive containing the shared library and a `lindera.yml` matching the dictionary that archive embedded. Unpack it and point `LINDERA_CONFIG_FILE` at that file:

```sh
% unzip lindera-sqlite-x86_64-unknown-linux-gnu-v7.3.0.zip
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

## Set environment variable for Lindera configuration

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

A table whose `tokenize` has no argument `config` reads the file of the variable whenever a process opens it, to create it or to query it. Without the variable, such a table can be neither created nor queried: the statement fails with `error in tokenizer constructor` (`SQLITE_ERROR`), and the cause goes to the standard error of the process. Every process that opens the database has to name the same file, or a query is analyzed otherwise than the index was. The argument `config` of `tokenize` keeps the file in the schema of the table instead: see [Create table using FTS5 with Lindera tokenizer](#create-table-using-fts5-with-lindera-tokenizer).

## Then start SQLite

```sh
% sqlite3 example.db
```

## Load extension

```sql
sqlite> .load ./target/debug/liblindera_sqlite lindera_fts5_tokenizer_init
```

The extension needs SQLite 3.20.0 or later, with FTS5, and refuses to load into an older one: it takes the API of FTS5 with `sqlite3_bind_pointer`, which SQLite 3.20.0 added.

## Create table using FTS5 with Lindera tokenizer

With the configuration file that `LINDERA_CONFIG_FILE` names:

```sql
sqlite> CREATE VIRTUAL TABLE example USING fts5(content, tokenize='lindera_tokenizer');
```

Or with a configuration file of the table's own, which needs no variable:

```sql
sqlite> CREATE VIRTUAL TABLE example USING fts5(content, tokenize = "lindera_tokenizer config 'resources/lindera.yml'");
```

The value of `tokenize` is the name of the tokenizer, followed by its arguments:

| Argument | What it does |
| --- | --- |
| `config <path>` | The configuration file of the table, read from the working directory of the process when the path is relative. Without it, the file that `LINDERA_CONFIG_FILE` names |
| `query any` | A string of a query finds the documents with any of its tokens, in place of the phrase of them: its tokens go to one position, as synonyms of one another (see [Index dependency pairs](#index-dependency-pairs)) |

The value of `tokenize` is kept in the schema of the database, so a table is analyzed with the same configuration whenever it is opened, and a relative path has to hold from the working directory of every process that opens it. A wrong argument, or a configuration that does not load, fails `CREATE VIRTUAL TABLE` with `error in tokenizer constructor`: the cause goes to the standard error of the process.

## Insert data

```sql
sqlite> INSERT INTO example(content) VALUES ("Ｌｉｎｄｅｒａは形態素解析ｴﾝｼﾞﾝです。ユーザー辞書も利用可能です。");
```

## Search data

```sql
sqlite> SELECT * FROM example WHERE content MATCH "Lindera" ORDER BY bm25(example) LIMIT 10;
```

## Rebuild an index made with an earlier release

Release 7.2.0 changes which tokens two configurations remove: `resources/lindera.yml` (IPADIC, also in the CJK archives) removes opening brackets and conjunctive particles, such as て, で, が, ので and けれど, and `resources/lindera-unidic.yml` removes particles, punctuation and brackets, which it kept before. A query is tokenized with the new configuration, so a phrase query no longer matches text indexed with the earlier one. Rebuild such a table once, with the `rebuild` command of FTS5:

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

[`examples/rust/src/bin/dependency_pairs.rs`](examples/rust/src/bin/dependency_pairs.rs) uses the filter in search, and compares five ways to query the same index, three with the words alone and two with the pairs. [lindera-tantivy](https://github.com/lindera/lindera-tantivy/blob/main/examples/dependency_pairs.rs) has an example of the same kind. The dependencies cannot reach an index through `lindera_tokenizer`, so the example calls Lindera itself to make pairs of words from the dependencies, and keeps them in a table of their own. It runs with IPADIC, and with UniDic when its first argument is `unidic` ([With UniDic](#with-unidic)). Its tables are:

- `docs`: the text, in FTS5 with `lindera_tokenizer`. Before it loads the extension, the example sets `LINDERA_CONFIG_FILE` to [`examples/ipadic.yml`](examples/ipadic.yml), which keeps the base forms of the nouns, the verbs and the adjectives.
- `doc_pairs`: the pairs of each document, one per row, in a plain table. Each bunsetsu that depends on another gives A, `<word>><head word>`, and B, `<word>/<particle>><head word>`, from the base form of the head word of each bunsetsu and the particle of the first one: 頭痛を治す gives `頭痛>治す` and `頭痛/を>治す`.

The 20 documents and the 3 queries are in [`examples/documents.tsv`](examples/documents.tsv) and [`examples/queries.tsv`](examples/queries.tsv), which the examples in Rust and in Python both read. The documents are in a group for each query, and the output gives what each query looks for on its line `intent`: A for Q1 犬が人を噛んだ, a dog that bites a person, the dog being the subject; B for Q2 駅に近いホテル, a hotel that is near the station; and C for Q3 頭痛を治す薬, a medicine that cures a headache. A group has the text of its query, the same meaning in other words, and the words of the query in other relations, or some of them, so that the ways find different documents. The groups are on different subjects, so that each word of a query is in less than half of the documents: FTS5 floors at 1e-6 the IDF of a word that half of them or more have, and such a word would weigh nothing.

The table names the five ways by their headings in the output, which say what each is for, and gives their FTS5 queries of Q1. Each way scores a document by `-bm25(docs)`, and orders the documents of the same score as they were added:

| Way | FTS5 query of Q1 | Documents found |
| --- | --- | --- |
| OR: every document on the subject | `"犬が" OR "人を" OR "噛んだ"` | Those with any of the words |
| AND: every word, in any relation | `"犬が" AND "人を" AND "噛んだ"` | Those with all of them |
| Phrase: the text of the query itself | `"犬が人を噛んだ"` | Those with them in the order of the query, next to each other |
| OR + pairs: the same relations first | As OR | Those of OR, with 1 added to the score for each pair A of the query that a document has, and 0.05 for each pair B, as measured ([Measuring the weights](#measuring-the-weights)) |
| OR, a pair B: only the documents where a word has the role of the query | As OR | Those of OR that have a pair B of the query, `人/を>噛む` or `犬/が>噛む`: a word of the query with its particle and its head |

`bm25()` is lower for a better match, hence the minus. FTS5 analyzes each string of a MATCH with the tokenizer of the table, and a base form alone can be analyzed as another word: 嫌い, the base form of 嫌いだ, gives 嫌う when it stands alone. So OR and AND join the bunsetsu of the query as they are written, each in double quotes, and not its words. The phrase is the query whole, in double quotes. A token that the configuration drops, such as a particle, leaves no gap in FTS5, so the phrase 市販の薬 finds 市販薬の. lindera-tantivy keeps the positions of the dropped tokens, and its phrase does not (lindera/lindera-tantivy#125).

With the pairs of the query in a table `query_pairs (pair, kind, weight)`, one statement ranks the documents for the two ways with the pairs:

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
       docs.text,
       -bm25(docs) AS by_words,
       -bm25(docs) + coalesce(boosts.boost, 0.0) AS with_pairs,
       coalesce(boosts.matched, '') AS matched
FROM docs LEFT JOIN boosts ON boosts.doc = docs.rowid
WHERE docs MATCH ?1
ORDER BY with_pairs DESC, docs.rowid
```

OR, a pair B orders by `by_words` and adds a condition to the `WHERE` clause:

```sql
AND EXISTS (
    SELECT 1
    FROM query_pairs JOIN doc_pairs ON doc_pairs.pair = query_pairs.pair
    WHERE query_pairs.kind = 'B' AND doc_pairs.doc = docs.rowid
)
```

OR, AND and the phrase take the same statement, ordered by `by_words`.

Run it with IPADIC. The target builds the extension with `embed-ipadic`, and the example with the features `embed-ipadic` and `embed-dependency-ipadic` of its package, `examples/rust`:

```sh
% make dependency-pairs
```

<!-- the output of dependency_pairs -->

```text
## Documents
A1 犬が人を噛んだ。
   bunsetsu: 犬が→噛んだ。  人を→噛んだ。  噛んだ。→(root)
   A: 人>噛む 犬>噛む
   B: 人/を>噛む 犬/が>噛む
A2 人を犬が噛んだ。
   bunsetsu: 人を→噛んだ。  犬が→噛んだ。  噛んだ。→(root)
   A: 人>噛む 犬>噛む
   B: 人/を>噛む 犬/が>噛む
A3 人が犬を噛んだ。
   bunsetsu: 人が→噛んだ。  犬を→噛んだ。  噛んだ。→(root)
   A: 人>噛む 犬>噛む
   B: 人/が>噛む 犬/を>噛む
A4 犬が噛んだ人が病院に運ばれた。
   bunsetsu: 犬が→噛んだ  噛んだ→人が  人が→運ばれた。  病院に→運ばれた。  運ばれた。→(root)
   A: 人>運ぶ 噛む>人 犬>噛む 病院>運ぶ
   B: 人/が>運ぶ 犬/が>噛む 病院/に>運ぶ
A5 人が犬に噛まれた。
   bunsetsu: 人が→噛まれた。  犬に→噛まれた。  噛まれた。→(root)
   A: 人>噛む 犬>噛む
   B: 人/が>噛む 犬/に>噛む
A6 犬と遊んだ人が猫に噛まれた。
   bunsetsu: 犬と→遊んだ  遊んだ→人が  人が→噛まれた。  猫に→噛まれた。  噛まれた。→(root)
   A: 人>噛む 犬>遊ぶ 猫>噛む 遊ぶ>人
   B: 人/が>噛む 犬/と>遊ぶ 猫/に>噛む
A7 猫が人を噛んだ。
   bunsetsu: 猫が→噛んだ。  人を→噛んだ。  噛んだ。→(root)
   A: 人>噛む 猫>噛む
   B: 人/を>噛む 猫/が>噛む
A8 犬が吠えた。
   bunsetsu: 犬が→吠えた。  吠えた。→(root)
   A: 犬>吠える
   B: 犬/が>吠える
B1 駅に近いホテルに泊まった。
   bunsetsu: 駅に→近い  近い→ホテルに  ホテルに→泊まった。  泊まった。→(root)
   A: ホテル>泊まる 近い>ホテル 駅>近い
   B: ホテル/に>泊まる 駅/に>近い
B2 そのホテルは駅に近い。
   bunsetsu: その→ホテルは  ホテルは→近い。  駅に→近い。  近い。→(root)
   A: その>ホテル ホテル>近い 駅>近い
   B: ホテル/は>近い 駅/に>近い
B3 駅から遠いが海に近いホテルだ。
   bunsetsu: 駅から→遠いが  遠いが→近い  海に→近い  近い→ホテルだ。  ホテルだ。→(root)
   A: 海>近い 近い>ホテル 遠い>近い 駅>遠い
   B: 海/に>近い 遠い/が>近い 駅/から>遠い
B4 駅の近くのホテルを探した。
   bunsetsu: 駅の→近くの  近くの→ホテルを  ホテルを→探した。  探した。→(root)
   A: ホテル>探す 近く>ホテル 駅>近く
   B: ホテル/を>探す 近く/の>ホテル 駅/の>近く
B5 駅に近い公園で遊んだ。
   bunsetsu: 駅に→近い  近い→公園で  公園で→遊んだ。  遊んだ。→(root)
   A: 公園>遊ぶ 近い>公園 駅>近い
   B: 公園/で>遊ぶ 駅/に>近い
B6 ホテルの朝食がおいしい。
   bunsetsu: ホテルの→朝食が  朝食が→おいしい。  おいしい。→(root)
   A: ホテル>朝食 朝食>おいしい
   B: ホテル/の>朝食 朝食/が>おいしい
C1 頭痛を治す薬を買った。
   bunsetsu: 頭痛を→治す  治す→薬を  薬を→買った。  買った。→(root)
   A: 治す>薬 薬>買う 頭痛>治す
   B: 薬/を>買う 頭痛/を>治す
C2 この薬は頭痛を治す。
   bunsetsu: この→薬は  薬は→治す。  頭痛を→治す。  治す。→(root)
   A: この>薬 薬>治す 頭痛>治す
   B: 薬/は>治す 頭痛/を>治す
C3 薬で頭痛を治した。
   bunsetsu: 薬で→治した。  頭痛を→治した。  治した。→(root)
   A: 薬>治す 頭痛>治す
   B: 薬/で>治す 頭痛/を>治す
C4 頭痛は治さずに放置した。薬は嫌いだ。
   bunsetsu: 頭痛は→治さずに  治さずに→放置した。  放置した。→(root)  薬は→嫌いだ。  嫌いだ。→(root)
   A: 治す>放置 薬>嫌い 頭痛>治す
   B: 治す/に>放置 薬/は>嫌い 頭痛/は>治す
C5 この薬を飲むと頭痛になることがある。
   bunsetsu: この→薬を  薬を→飲むと  飲むと→なることがある。  頭痛に→なることがある。  なることがある。→(root)
   A: この>薬 薬>飲む 頭痛>なる 飲む>なる
   B: 薬/を>飲む 頭痛/に>なる 飲む/と>なる
C6 頭痛に効く薬を探した。
   bunsetsu: 頭痛に→効く  効く→薬を  薬を→探した。  探した。→(root)
   A: 効く>薬 薬>探す 頭痛>効く
   B: 薬/を>探す 頭痛/に>効く

## Queries
Q1 犬が人を噛んだ
   intent: a dog bites a person (the dog is the subject)
   bunsetsu: 犬が→噛んだ  人を→噛んだ  噛んだ→(root)
   words: 犬 人 噛む
   A: 人>噛む 犬>噛む
   B: 人/を>噛む 犬/が>噛む
   [OR: every document on the subject] "犬が" OR "人を" OR "噛んだ"
      1.  1.96  A1 犬が人を噛んだ。
      2.  1.96  A2 人を犬が噛んだ。
      3.  1.96  A3 人が犬を噛んだ。
      4.  1.75  A5 人が犬に噛まれた。
      5.  1.45  A4 犬が噛んだ人が病院に運ばれた。
      6.  1.45  A6 犬と遊んだ人が猫に噛まれた。
      7.  1.30  A7 猫が人を噛んだ。
      8.  0.74  A8 犬が吠えた。
   [AND: every word, in any relation] "犬が" AND "人を" AND "噛んだ"
      1.  1.96  A1 犬が人を噛んだ。
      2.  1.96  A2 人を犬が噛んだ。
      3.  1.96  A3 人が犬を噛んだ。
      4.  1.75  A5 人が犬に噛まれた。
      5.  1.45  A4 犬が噛んだ人が病院に運ばれた。
      6.  1.45  A6 犬と遊んだ人が猫に噛まれた。
   [phrase: the text of the query itself] "犬が人を噛んだ"
      1.  2.84  A1 犬が人を噛んだ。
   [OR + pairs: the same relations first; +1 a pair A, +0.05 a pair B]
      1.  4.06  A1 犬が人を噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      2.  4.06  A2 人を犬が噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      3.  3.96  A3 人が犬を噛んだ。  (人>噛む 犬>噛む)
      4.  3.75  A5 人が犬に噛まれた。  (人>噛む 犬>噛む)
      5.  2.50  A4 犬が噛んだ人が病院に運ばれた。  (犬>噛む 犬/が>噛む)
      6.  2.45  A6 犬と遊んだ人が猫に噛まれた。  (人>噛む)
      7.  2.35  A7 猫が人を噛んだ。  (人>噛む 人/を>噛む)
      8.  0.74  A8 犬が吠えた。
   [OR, a pair B: only the documents where a word has the role of the query (人/を>噛む, 犬/が>噛む)]
      1.  1.96  A1 犬が人を噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      2.  1.96  A2 人を犬が噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      3.  1.45  A4 犬が噛んだ人が病院に運ばれた。  (犬>噛む 犬/が>噛む)
      4.  1.30  A7 猫が人を噛んだ。  (人>噛む 人/を>噛む)
Q2 駅に近いホテル
   intent: a hotel that is near the station
   bunsetsu: 駅に→近い  近い→ホテル  ホテル→(root)
   words: 駅 近い ホテル
   A: 近い>ホテル 駅>近い
   B: 駅/に>近い
   [OR: every document on the subject] "駅に" OR "近い" OR "ホテル"
      1.  3.74  B2 そのホテルは駅に近い。
      2.  3.35  B1 駅に近いホテルに泊まった。
      3.  3.04  B3 駅から遠いが海に近いホテルだ。
      4.  2.32  B5 駅に近い公園で遊んだ。
      5.  2.06  B4 駅の近くのホテルを探した。
      6.  1.15  B6 ホテルの朝食がおいしい。
   [AND: every word, in any relation] "駅に" AND "近い" AND "ホテル"
      1.  3.74  B2 そのホテルは駅に近い。
      2.  3.35  B1 駅に近いホテルに泊まった。
      3.  3.04  B3 駅から遠いが海に近いホテルだ。
   [phrase: the text of the query itself] "駅に近いホテル"
      1.  2.55  B1 駅に近いホテルに泊まった。
   [OR + pairs: the same relations first; +1 a pair A, +0.05 a pair B]
      1.  5.40  B1 駅に近いホテルに泊まった。  (近い>ホテル 駅>近い 駅/に>近い)
      2.  4.79  B2 そのホテルは駅に近い。  (駅>近い 駅/に>近い)
      3.  4.04  B3 駅から遠いが海に近いホテルだ。  (近い>ホテル)
      4.  3.37  B5 駅に近い公園で遊んだ。  (駅>近い 駅/に>近い)
      5.  2.06  B4 駅の近くのホテルを探した。
      6.  1.15  B6 ホテルの朝食がおいしい。
   [OR, a pair B: only the documents where a word has the role of the query (駅/に>近い)]
      1.  3.74  B2 そのホテルは駅に近い。  (駅>近い 駅/に>近い)
      2.  3.35  B1 駅に近いホテルに泊まった。  (近い>ホテル 駅>近い 駅/に>近い)
      3.  2.32  B5 駅に近い公園で遊んだ。  (駅>近い 駅/に>近い)
Q3 頭痛を治す薬
   intent: a medicine that cures a headache
   bunsetsu: 頭痛を→治す  治す→薬  薬→(root)
   words: 頭痛 治す 薬
   A: 治す>薬 頭痛>治す
   B: 頭痛/を>治す
   [OR: every document on the subject] "頭痛を" OR "治す" OR "薬"
      1.  3.22  C2 この薬は頭痛を治す。
      2.  3.22  C3 薬で頭痛を治した。
      3.  2.89  C1 頭痛を治す薬を買った。
      4.  2.40  C4 頭痛は治さずに放置した。薬は嫌いだ。
      5.  1.60  C6 頭痛に効く薬を探した。
      6.  1.32  C5 この薬を飲むと頭痛になることがある。
   [AND: every word, in any relation] "頭痛を" AND "治す" AND "薬"
      1.  3.22  C2 この薬は頭痛を治す。
      2.  3.22  C3 薬で頭痛を治した。
      3.  2.89  C1 頭痛を治す薬を買った。
      4.  2.40  C4 頭痛は治さずに放置した。薬は嫌いだ。
   [phrase: the text of the query itself] "頭痛を治す薬"
      1.  2.55  C1 頭痛を治す薬を買った。
   [OR + pairs: the same relations first; +1 a pair A, +0.05 a pair B]
      1.  4.94  C1 頭痛を治す薬を買った。  (治す>薬 頭痛>治す 頭痛/を>治す)
      2.  4.27  C2 この薬は頭痛を治す。  (頭痛>治す 頭痛/を>治す)
      3.  4.27  C3 薬で頭痛を治した。  (頭痛>治す 頭痛/を>治す)
      4.  3.40  C4 頭痛は治さずに放置した。薬は嫌いだ。  (頭痛>治す)
      5.  1.60  C6 頭痛に効く薬を探した。
      6.  1.32  C5 この薬を飲むと頭痛になることがある。
   [OR, a pair B: only the documents where a word has the role of the query (頭痛/を>治す)]
      1.  3.22  C2 この薬は頭痛を治す。  (頭痛>治す 頭痛/を>治す)
      2.  3.22  C3 薬で頭痛を治した。  (頭痛>治す 頭痛/を>治す)
      3.  2.89  C1 頭痛を治す薬を買った。  (治す>薬 頭痛>治す 頭痛/を>治す)
```

<!-- end of the output of dependency_pairs -->

How to read it:

- OR finds every document with a word of the query, down to A8 犬が吠えた and B6 ホテルの朝食がおいしい.
- AND drops the documents without a word of the query: A7 and A8, B4 to B6, C5 and C6. It keeps the documents that have every word in another relation: A3, where a man bites a dog, A5 and A6, B3, a hotel near the sea and far from the station, and C4, which does not cure.
- The phrase finds the text of the query alone: A1, B1 and C1. The same meaning in another word order, A2, B2 and C2, is not a phrase.
- OR + pairs puts first the documents whose words relate as those of the query: A1 and A2, with the four pairs of Q1, B1, with the three of Q2, then B2, whose `ホテル>近い` is not the `近い>ホテル` of Q2, and C1, C2 and C3. A3, where a man bites a dog, has the two pairs A of Q1 and no pair B, and stays third, 0.10 below A1 and A2: the pairs B tell the subject from the object, but a pair B adds 0.05 alone, the weight measured on JQaRA.
- OR, a pair B keeps the documents in which a word has the particle of the query and the same head: it drops A3, A5, the passive, and C4, whose 頭痛 has は, and keeps A7 and B5, which do not have every word.

The limits, as the output shows them:

- The passive gives other pairs: A5 人が犬に噛まれた, the event of Q1, has `犬/に>噛む` and `人/が>噛む`, so OR, a pair B drops it, and OR + pairs adds the pairs A of Q1 alone to it, as to A3, where a man bites a dog.
- The pairs A do not tell negation apart: C4 頭痛は治さずに has `頭痛>治す`, which OR + pairs adds to its score.
- A pair does not need the other words of the query: B5 駅に近い公園で遊んだ, without ホテル, gains 1.05 from its pairs, as B2 does, and A7 猫が人を噛んだ, without 犬, gains 1.05, as A4 does. With these documents, neither comes above a document with every word.
- The order that the pairs give depends on how high the words score, and that depends on the engine and on the documents. The IDF of `bm25()` of FTS5 is `log((N - n + 0.5) / (n + 0.5))`, for N documents of which n have the word, floored at 1e-6 when n is half of N or more, where Tantivy has `ln(1 + (N - n + 0.5) / (n + 0.5))`. With these documents, Tantivy scores the words higher (lindera/lindera-tantivy#125). The weights here are measured with FTS5 ([Measuring the weights](#measuring-the-weights)), and those of lindera-tantivy, 0.25 for a pair A and 0.5 for a pair B, with Tantivy.
- Other words of the same meaning do not match: 近く in B4 is not 近い, and 効く in C6 is not 治す. Only OR finds them.
- The analysis is not always right: finding the bunsetsu from the morphemes, the model for IPADIC gives the right head for 84.72% to 86.11% of them (the section "Accuracy" of the [parsing docs of Lindera](https://github.com/lindera/lindera/blob/v7.3.0/docs/src/lindera-dependency/parsing.md#accuracy)).

The extension itself can also index the pairs, without a table that the caller fills: see [Index dependency pairs](#index-dependency-pairs).

### Measuring the weights

The weights of OR + pairs, 1 for a pair A and 0.05 for a pair B, are measured on [JQaRA](https://huggingface.co/datasets/hotchpotch/JQaRA), a set of Japanese quiz questions, each with candidate passages of Wikipedia judged relevant when they have the answer, as lindera-tantivy measures its own ([its section "Measuring the weights"](https://github.com/lindera/lindera-tantivy#measuring-the-weights)). The questions of JQaRA come from [JAQKET](https://sites.google.com/view/project-aio/dataset) (CC BY-SA 4.0), and its passages from Wikipedia (CC BY-SA 4.0 or GFDL), so it is downloaded to run the measurement, and is not in this repository. The program in [`eval/`](eval/src/main.rs), a Cargo project of its own that CI neither builds nor runs, measures them:

- As the evaluator of JQaRA does, it ranks the candidates of each question among themselves, each as its title and its text, in FTS5 tables of their own, with IPADIC: 1,667 questions with 100 candidates each in the split test, and 1,737 with 50 in the split dev.
- The words and the pairs are those of the example, made by the same code, the module `pairs` of the package of the examples, `examples/rust`: an OR of the bunsetsu of the question, scored by `-bm25()` with the configuration of the example, and the pairs A and B of the question that a candidate has. A candidate that the OR does not find ranks last, as the example does not find it. Candidates of the same score are in the order of a hash of their ID: JQaRA lists the relevant ones near the top.
- It compares four ways: the words alone; the words plus a constant for each pair, as the example; the words plus the BM25 of the pairs times a weight, from FTS5 tables of the pairs; and the words times 1 plus a weight for each pair.
- For each way, the weights for the pairs A and B with the best nDCG@10 on dev, each among six values, or eight for the constants, are measured on test. p is that of a paired randomization test of the nDCG@10 of each question against the words alone, with 10,000 rounds.

| Way | Weights | nDCG@10 on dev | nDCG@10 on test | MRR@10 on test | p against the words alone |
| --- | --- | --- | --- | --- | --- |
| Words alone | - | 0.6862 | 0.4428 | 0.6858 | - |
| Words + constant per pair | A 1, B 0.05 | 0.6908 | 0.4479 | 0.6990 | 0.0012 |
| Words + weight × BM25 of the pairs | A 0.25, B 0 | 0.6898 | 0.4440 | 0.6908 | 0.3835 |
| Words × (1 + weight per pair) | A 0.25, B 0 | 0.6901 | 0.4483 | 0.7012 | 0.0002 |
| Words + constant per pair, the former weights of the example | A 1, B 2 | - | 0.4397 | 0.6954 | 0.2425 |

A constant for each pair, the simplest of the ways, raises nDCG@10 on test by 0.0051 over the words alone, and the words times 1 plus a weight for each pair do about as well. The pairs A do it: the pairs B add 0.05 to their pairs A with the constants, and nothing in the other ways. The former weights of the example, 1 and 2, lowered nDCG@10 by 0.0031, which the test does not tell from chance. With Tantivy, lindera-tantivy measures 0.25 for a pair A and 0.5 for a pair B: the engines score the words differently. The candidates of a question of JQaRA are on its subject, and FTS5 floors the IDF of a word that half of them or more have: of the candidates that the words find, 21% on dev and 25% on test score below 0.001 by the words, and among those, only the pairs raise one above another. The words alone give 0.4428, where lindera-tantivy measures 0.4848 with Tantivy. The relevant passages of JQaRA are those with the answer of a question, not those that state the relations of the question, so these numbers tell how much the pairs help to find the answers of quiz questions.

The program also measures the statement of the section [Index dependency pairs](#index-dependency-pairs), with its three tables and their configurations, all with `query any`, and the question whole as its string. A candidate that the table of the words does not find ranks last, as the statement keeps the documents of that table alone. The weights of the pairs and of the pairs with a particle each try the six values of the BM25 of the pairs above:

| Way | Weights | nDCG@10 on dev | nDCG@10 on test | MRR@10 on test | p against the words alone |
| --- | --- | --- | --- | --- | --- |
| Words alone, `query any` | - | 0.6018 | 0.2776 | 0.4534 | - |
| Words + weights × BM25 of the pairs, `query any` | pairs 0, with a particle 0 | 0.6018 | 0.2776 | 0.4534 | 1.0000 |
| Words + weights × BM25 of the pairs, `query any`, the former weights of the section | pairs 1, with a particle 2 | - | 0.2806 | 0.4428 | 0.5647 |

The statement ranks the candidates of JQaRA poorly, and the pairs do not help it: the weights best on dev are 0 for both, and those of the section, 1 and 2, raise nDCG@10 on test by 0.0030 alone, which the test does not tell from chance. With `query any`, the IDF of the words is that of the candidates with any word of the question, and nearly every candidate of a question has one: of the candidates that the words of the section find, 99.6% on dev and 99.9% on test score below 0.001 by the words. Its words alone give 0.2776, where the OR of the bunsetsu of the example gives 0.4428. The section keeps its weights, which order the documents of the example, whose groups are on different subjects; to rank documents on one subject, the example does better.

Run it from the root of the repository with the two files of JQaRA, and the extension built with IPADIC and its model of dependencies, which the tables of the pairs of the section need. It takes about a minute on a machine with 32 cores, once built:

```shell
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/dev-00000-of-00001.parquet
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/test-00000-of-00001.parquet
cargo build --release --features=embed-ipadic,embed-dependency-ipadic
LINDERA_SQLITE_LIB_DIR=$PWD/target/release cargo run --release --manifest-path eval/Cargo.toml -- dev-00000-of-00001.parquet test-00000-of-00001.parquet
```

### With UniDic

```sh
% make dependency-pairs DICTIONARY=unidic
```

The configuration for UniDic, [`examples/unidic.yml`](examples/unidic.yml), also keeps 代名詞, 形状詞 and 接尾辞, which UniDic gives a first level of their own to, and which IPADIC tags under the nouns, the verbs and the adjectives. With these documents, the output differs from the one with IPADIC in the scores alone: the bunsetsu and the pairs are the same, and each way finds the same documents in the same order. The configuration for IPADIC keeps れる, the passive of 噛まれた and 運ばれた in A4, A5 and A6, and the one for UniDic drops it, so the documents have other lengths, and `bm25()` other scores. Q1 with OR + pairs, for example:

```text
   [OR + pairs: the same relations first; +1 a pair A, +0.05 a pair B]
      1.  4.03  A1 犬が人を噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      2.  4.03  A2 人を犬が噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      3.  3.93  A3 人が犬を噛んだ。  (人>噛む 犬>噛む)
      4.  3.93  A5 人が犬に噛まれた。  (人>噛む 犬>噛む)
      5.  2.61  A4 犬が噛んだ人が病院に運ばれた。  (犬>噛む 犬/が>噛む)
      6.  2.56  A6 犬と遊んだ人が猫に噛まれた。  (人>噛む)
      7.  2.34  A7 猫が人を噛んだ。  (人>噛む 人/を>噛む)
      8.  0.73  A8 犬が吠えた。
```

Finding the bunsetsu from the morphemes, the model for `unidic` gives the right head for 84.81% to 86.00% of them, about as the model for IPADIC does (the section "With UniDic" of the [parsing docs of Lindera](https://github.com/lindera/lindera/blob/v7.3.0/docs/src/lindera-dependency/parsing.md#with-unidic)).

### Compare with vector search

[`examples/python/compare.py`](examples/python/compare.py) searches the same documents for the same queries by vector search too, on SQLite, and puts the ways side by side. Its 20 documents are handmade to show how the ways work, not how well, which [Measuring the weights](#measuring-the-weights) measures for the words and the pairs. CI does not run it.

For each query, and for each of the embedding models [intfloat/multilingual-e5-base](https://huggingface.co/intfloat/multilingual-e5-base) and [cl-nagoya/ruri-v3-310m](https://huggingface.co/cl-nagoya/ruri-v3-310m), it ranks the documents by:

| Column | Ranking |
| --- | --- |
| Words | OR of the example: the bunsetsu of the query in FTS5 with `lindera_tokenizer` and `ipadic.yml`, by `-bm25()`. `-` for a document that it does not find |
| Words + pairs | OR + pairs of the example: 1 added for each pair A of the query that a document has, and 0.05 for each pair B |
| Vector | The cosine distance of the embeddings of the query and of the document in a `vec0` table of [sqlite-vec](https://github.com/asg017/sqlite-vec), with the prefixes that the card of each model gives |
| RRF | Reciprocal rank fusion of Words + pairs and Vector: the sum of 1 / (60 + place), with nothing from Words + pairs for a document that it does not find |
| Top 10 by pairs | The 10 nearest documents, by the number of pairs of the query that they have, the nearest first among equals. `-` for the others |
| Top 10, reranker | The same 10, by the score of the cross-encoder [cl-nagoya/ruri-v3-reranker-310m](https://huggingface.co/cl-nagoya/ruri-v3-reranker-310m) for the query and the document |

The script makes the bunsetsu and the pairs with the Python package of Lindera, as the example does, from the IPADIC dictionary and the model of the dependency filter of the release v7.3.0 of Lindera, and loads the extension and sqlite-vec into the `sqlite3` of Python. That Python has to load extensions, which `sqlite3.connect(":memory:").enable_load_extension` tells: the system Python of Ubuntu does, with the package of `venv` for it, and pyenv builds one that does with `PYTHON_CONFIGURE_OPTS="--enable-loadable-sqlite-extensions"`. The file `.python-version` of the repository names Python 3.14.8 to pyenv, which the steps below were checked with: build it with that option, `PYTHON_CONFIGURE_OPTS="--enable-loadable-sqlite-extensions" pyenv install 3.14.8`. On Linux, from the root of the repository:

```shell
python3 -m venv .venv
.venv/bin/pip install torch==2.15.0 --index-url https://download.pytorch.org/whl/cpu
.venv/bin/pip install -r examples/python/requirements.txt
curl -LO https://github.com/lindera/lindera/releases/download/v7.3.0/lindera-ipadic-7.3.0.zip
curl -LO https://github.com/lindera/lindera/releases/download/v7.3.0/lindera-dependency-ipadic-7.3.0.zip
unzip lindera-ipadic-7.3.0.zip
unzip lindera-dependency-ipadic-7.3.0.zip
cargo build --release --features=embed-ipadic
.venv/bin/python examples/python/compare.py --extension target/release/liblindera_sqlite.so --dictionary lindera-ipadic --model lindera-dependency-ipadic/dependency.model
```

The first run downloads the three models, about 3.5 GB, at the revisions that the script names. It prints:

<!-- the output of compare -->

- Embedding models: intfloat/multilingual-e5-base (d128750597153bb5987e10b1c3493a34e5a4502a), cl-nagoya/ruri-v3-310m (18b60fb8c2b9df296fb4212bb7d23ef94e579cd3)
- Reranker: cl-nagoya/ruri-v3-reranker-310m (bb46934ee9ed09f850b9fcff17501b3ef7ddb2b3)
- Weights of OR + pairs: 1 for a pair A, 0.05 for a pair B; N = 10; k of RRF = 60

**Q1 犬が人を噛んだ**: a dog bites a person (the dog is the subject). Pairs A: 人>噛む 犬>噛む; pairs B: 人/を>噛む 犬/が>噛む

multilingual-e5-base:

| Document | Pairs | Words | Words + pairs | Vector | RRF | Top 10 by pairs | Top 10, reranker |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A1 犬が人を噛んだ。 | 人/を>噛む 人>噛む 犬/が>噛む 犬>噛む | 1 (1.96) | 1 (4.06) | 1 (0.056) | 1 (0.0328) | 1 | 1 (0.982) |
| A2 人を犬が噛んだ。 | 人/を>噛む 人>噛む 犬/が>噛む 犬>噛む | 2 (1.96) | 2 (4.06) | 2 (0.064) | 2 (0.0323) | 2 | 3 (0.922) |
| A3 人が犬を噛んだ。 | 人>噛む 犬>噛む | 3 (1.96) | 3 (3.96) | 3 (0.074) | 3 (0.0317) | 3 | 5 (0.726) |
| A5 人が犬に噛まれた。 | 人>噛む 犬>噛む | 4 (1.75) | 4 (3.75) | 4 (0.075) | 4 (0.0312) | 4 | 2 (0.923) |
| A4 犬が噛んだ人が病院に運ばれた。 | 犬/が>噛む 犬>噛む | 5 (1.45) | 5 (2.50) | 5 (0.101) | 5 (0.0308) | 5 | 4 (0.897) |
| A6 犬と遊んだ人が猫に噛まれた。 | 人>噛む | 6 (1.45) | 6 (2.45) | 6 (0.110) | 6 (0.0303) | 7 | 7 (0.025) |
| A7 猫が人を噛んだ。 | 人/を>噛む 人>噛む | 7 (1.30) | 7 (2.35) | 7 (0.116) | 7 (0.0299) | 6 | 6 (0.041) |
| A8 犬が吠えた。 | - | 8 (0.74) | 8 (0.74) | 8 (0.123) | 8 (0.0294) | 8 | 8 (0.005) |
| C3 薬で頭痛を治した。 | - | - | - | 9 (0.209) | 9 (0.0145) | 9 | 10 (0.001) |
| B1 駅に近いホテルに泊まった。 | - | - | - | 10 (0.218) | 10 (0.0143) | 10 | 9 (0.001) |
| C4 頭痛は治さずに放置した。薬は嫌いだ。 | - | - | - | 11 (0.219) | 11 (0.0141) | - | - |
| C1 頭痛を治す薬を買った。 | - | - | - | 12 (0.222) | 12 (0.0139) | - | - |
| C6 頭痛に効く薬を探した。 | - | - | - | 13 (0.222) | 13 (0.0137) | - | - |
| B5 駅に近い公園で遊んだ。 | - | - | - | 14 (0.228) | 14 (0.0135) | - | - |
| C2 この薬は頭痛を治す。 | - | - | - | 15 (0.235) | 15 (0.0133) | - | - |
| B4 駅の近くのホテルを探した。 | - | - | - | 16 (0.235) | 16 (0.0132) | - | - |
| C5 この薬を飲むと頭痛になることがある。 | - | - | - | 17 (0.237) | 17 (0.0130) | - | - |
| B2 そのホテルは駅に近い。 | - | - | - | 18 (0.243) | 18 (0.0128) | - | - |
| B6 ホテルの朝食がおいしい。 | - | - | - | 19 (0.249) | 19 (0.0127) | - | - |
| B3 駅から遠いが海に近いホテルだ。 | - | - | - | 20 (0.253) | 20 (0.0125) | - | - |

ruri-v3-310m:

| Document | Pairs | Words | Words + pairs | Vector | RRF | Top 10 by pairs | Top 10, reranker |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A2 人を犬が噛んだ。 | 人/を>噛む 人>噛む 犬/が>噛む 犬>噛む | 2 (1.96) | 2 (4.06) | 1 (0.075) | 1 (0.0325) | 1 | 3 (0.922) |
| A3 人が犬を噛んだ。 | 人>噛む 犬>噛む | 3 (1.96) | 3 (3.96) | 2 (0.077) | 3 (0.0320) | 3 | 5 (0.726) |
| A1 犬が人を噛んだ。 | 人/を>噛む 人>噛む 犬/が>噛む 犬>噛む | 1 (1.96) | 1 (4.06) | 3 (0.084) | 2 (0.0323) | 2 | 1 (0.982) |
| A5 人が犬に噛まれた。 | 人>噛む 犬>噛む | 4 (1.75) | 4 (3.75) | 4 (0.085) | 4 (0.0312) | 4 | 2 (0.923) |
| A4 犬が噛んだ人が病院に運ばれた。 | 犬/が>噛む 犬>噛む | 5 (1.45) | 5 (2.50) | 5 (0.086) | 5 (0.0308) | 5 | 4 (0.897) |
| A6 犬と遊んだ人が猫に噛まれた。 | 人>噛む | 6 (1.45) | 6 (2.45) | 6 (0.106) | 6 (0.0303) | 7 | 7 (0.025) |
| A7 猫が人を噛んだ。 | 人/を>噛む 人>噛む | 7 (1.30) | 7 (2.35) | 7 (0.119) | 7 (0.0299) | 6 | 6 (0.041) |
| A8 犬が吠えた。 | - | 8 (0.74) | 8 (0.74) | 8 (0.172) | 8 (0.0294) | 8 | 8 (0.005) |
| C5 この薬を飲むと頭痛になることがある。 | - | - | - | 9 (0.199) | 9 (0.0145) | 9 | 10 (0.001) |
| C3 薬で頭痛を治した。 | - | - | - | 10 (0.210) | 10 (0.0143) | 10 | 9 (0.001) |
| C2 この薬は頭痛を治す。 | - | - | - | 11 (0.212) | 11 (0.0141) | - | - |
| C6 頭痛に効く薬を探した。 | - | - | - | 12 (0.214) | 12 (0.0139) | - | - |
| C4 頭痛は治さずに放置した。薬は嫌いだ。 | - | - | - | 13 (0.217) | 13 (0.0137) | - | - |
| C1 頭痛を治す薬を買った。 | - | - | - | 14 (0.221) | 14 (0.0135) | - | - |
| B2 そのホテルは駅に近い。 | - | - | - | 15 (0.233) | 15 (0.0133) | - | - |
| B4 駅の近くのホテルを探した。 | - | - | - | 16 (0.234) | 16 (0.0132) | - | - |
| B1 駅に近いホテルに泊まった。 | - | - | - | 17 (0.236) | 17 (0.0130) | - | - |
| B6 ホテルの朝食がおいしい。 | - | - | - | 18 (0.237) | 18 (0.0128) | - | - |
| B3 駅から遠いが海に近いホテルだ。 | - | - | - | 19 (0.244) | 19 (0.0127) | - | - |
| B5 駅に近い公園で遊んだ。 | - | - | - | 20 (0.257) | 20 (0.0125) | - | - |

**Q2 駅に近いホテル**: a hotel that is near the station. Pairs A: 近い>ホテル 駅>近い; pairs B: 駅/に>近い

multilingual-e5-base:

| Document | Pairs | Words | Words + pairs | Vector | RRF | Top 10 by pairs | Top 10, reranker |
| --- | --- | --- | --- | --- | --- | --- | --- |
| B2 そのホテルは駅に近い。 | 駅/に>近い 駅>近い | 1 (3.74) | 2 (4.79) | 1 (0.091) | 1 (0.0325) | 2 | 2 (0.781) |
| B4 駅の近くのホテルを探した。 | - | 5 (2.06) | 5 (2.06) | 2 (0.104) | 3 (0.0315) | 5 | 4 (0.012) |
| B1 駅に近いホテルに泊まった。 | 近い>ホテル 駅/に>近い 駅>近い | 2 (3.35) | 1 (5.40) | 3 (0.113) | 2 (0.0323) | 1 | 1 (0.785) |
| B3 駅から遠いが海に近いホテルだ。 | 近い>ホテル | 3 (3.04) | 3 (4.04) | 4 (0.118) | 4 (0.0315) | 4 | 3 (0.018) |
| B5 駅に近い公園で遊んだ。 | 駅/に>近い 駅>近い | 4 (2.32) | 4 (3.37) | 5 (0.153) | 5 (0.0310) | 3 | 6 (0.001) |
| B6 ホテルの朝食がおいしい。 | - | 6 (1.15) | 6 (1.15) | 6 (0.157) | 6 (0.0303) | 6 | 5 (0.002) |
| C6 頭痛に効く薬を探した。 | - | - | - | 7 (0.220) | 7 (0.0149) | 7 | 10 (0.000) |
| A8 犬が吠えた。 | - | - | - | 8 (0.222) | 8 (0.0147) | 8 | 7 (0.000) |
| C3 薬で頭痛を治した。 | - | - | - | 9 (0.225) | 9 (0.0145) | 9 | 9 (0.000) |
| C1 頭痛を治す薬を買った。 | - | - | - | 10 (0.225) | 10 (0.0143) | 10 | 8 (0.000) |
| A4 犬が噛んだ人が病院に運ばれた。 | - | - | - | 11 (0.227) | 11 (0.0141) | - | - |
| A5 人が犬に噛まれた。 | - | - | - | 12 (0.229) | 12 (0.0139) | - | - |
| A2 人を犬が噛んだ。 | - | - | - | 13 (0.233) | 13 (0.0137) | - | - |
| C4 頭痛は治さずに放置した。薬は嫌いだ。 | - | - | - | 14 (0.233) | 14 (0.0135) | - | - |
| A3 人が犬を噛んだ。 | - | - | - | 15 (0.238) | 15 (0.0133) | - | - |
| A1 犬が人を噛んだ。 | - | - | - | 16 (0.240) | 16 (0.0132) | - | - |
| A6 犬と遊んだ人が猫に噛まれた。 | - | - | - | 17 (0.240) | 17 (0.0130) | - | - |
| C2 この薬は頭痛を治す。 | - | - | - | 18 (0.246) | 18 (0.0128) | - | - |
| A7 猫が人を噛んだ。 | - | - | - | 19 (0.247) | 19 (0.0127) | - | - |
| C5 この薬を飲むと頭痛になることがある。 | - | - | - | 20 (0.259) | 20 (0.0125) | - | - |

ruri-v3-310m:

| Document | Pairs | Words | Words + pairs | Vector | RRF | Top 10 by pairs | Top 10, reranker |
| --- | --- | --- | --- | --- | --- | --- | --- |
| B2 そのホテルは駅に近い。 | 駅/に>近い 駅>近い | 1 (3.74) | 2 (4.79) | 1 (0.057) | 1 (0.0325) | 2 | 2 (0.781) |
| B3 駅から遠いが海に近いホテルだ。 | 近い>ホテル | 3 (3.04) | 3 (4.04) | 2 (0.099) | 3 (0.0320) | 4 | 3 (0.018) |
| B1 駅に近いホテルに泊まった。 | 近い>ホテル 駅/に>近い 駅>近い | 2 (3.35) | 1 (5.40) | 3 (0.102) | 2 (0.0323) | 1 | 1 (0.785) |
| B4 駅の近くのホテルを探した。 | - | 5 (2.06) | 5 (2.06) | 4 (0.117) | 4 (0.0310) | 5 | 4 (0.012) |
| B6 ホテルの朝食がおいしい。 | - | 6 (1.15) | 6 (1.15) | 5 (0.161) | 6 (0.0305) | 6 | 5 (0.002) |
| B5 駅に近い公園で遊んだ。 | 駅/に>近い 駅>近い | 4 (2.32) | 4 (3.37) | 6 (0.191) | 5 (0.0308) | 3 | 6 (0.001) |
| C5 この薬を飲むと頭痛になることがある。 | - | - | - | 7 (0.249) | 7 (0.0149) | 7 | 9 (0.000) |
| C2 この薬は頭痛を治す。 | - | - | - | 8 (0.250) | 8 (0.0147) | 8 | 7 (0.000) |
| C3 薬で頭痛を治した。 | - | - | - | 9 (0.254) | 9 (0.0145) | 9 | 8 (0.000) |
| C6 頭痛に効く薬を探した。 | - | - | - | 10 (0.255) | 10 (0.0143) | 10 | 10 (0.000) |
| A8 犬が吠えた。 | - | - | - | 11 (0.255) | 11 (0.0141) | - | - |
| C4 頭痛は治さずに放置した。薬は嫌いだ。 | - | - | - | 12 (0.263) | 12 (0.0139) | - | - |
| A4 犬が噛んだ人が病院に運ばれた。 | - | - | - | 13 (0.266) | 13 (0.0137) | - | - |
| C1 頭痛を治す薬を買った。 | - | - | - | 14 (0.268) | 14 (0.0135) | - | - |
| A1 犬が人を噛んだ。 | - | - | - | 15 (0.276) | 15 (0.0133) | - | - |
| A5 人が犬に噛まれた。 | - | - | - | 16 (0.276) | 16 (0.0132) | - | - |
| A2 人を犬が噛んだ。 | - | - | - | 17 (0.281) | 17 (0.0130) | - | - |
| A3 人が犬を噛んだ。 | - | - | - | 18 (0.288) | 18 (0.0128) | - | - |
| A7 猫が人を噛んだ。 | - | - | - | 19 (0.292) | 19 (0.0127) | - | - |
| A6 犬と遊んだ人が猫に噛まれた。 | - | - | - | 20 (0.301) | 20 (0.0125) | - | - |

**Q3 頭痛を治す薬**: a medicine that cures a headache. Pairs A: 治す>薬 頭痛>治す; pairs B: 頭痛/を>治す

multilingual-e5-base:

| Document | Pairs | Words | Words + pairs | Vector | RRF | Top 10 by pairs | Top 10, reranker |
| --- | --- | --- | --- | --- | --- | --- | --- |
| C6 頭痛に効く薬を探した。 | - | 5 (1.60) | 5 (1.60) | 1 (0.108) | 3 (0.0318) | 5 | 5 (0.086) |
| C1 頭痛を治す薬を買った。 | 治す>薬 頭痛/を>治す 頭痛>治す | 3 (2.89) | 1 (4.94) | 2 (0.113) | 1 (0.0325) | 1 | 2 (0.645) |
| C2 この薬は頭痛を治す。 | 頭痛/を>治す 頭痛>治す | 1 (3.22) | 2 (4.27) | 3 (0.115) | 2 (0.0320) | 2 | 1 (0.852) |
| C3 薬で頭痛を治した。 | 頭痛/を>治す 頭痛>治す | 2 (3.22) | 3 (4.27) | 4 (0.115) | 4 (0.0315) | 3 | 3 (0.575) |
| C4 頭痛は治さずに放置した。薬は嫌いだ。 | 頭痛>治す | 4 (2.40) | 4 (3.40) | 5 (0.142) | 5 (0.0310) | 4 | 4 (0.178) |
| C5 この薬を飲むと頭痛になることがある。 | - | 6 (1.32) | 6 (1.32) | 6 (0.150) | 6 (0.0303) | 6 | 6 (0.029) |
| A8 犬が吠えた。 | - | - | - | 7 (0.196) | 7 (0.0149) | 7 | 10 (0.000) |
| A4 犬が噛んだ人が病院に運ばれた。 | - | - | - | 8 (0.205) | 8 (0.0147) | 8 | 7 (0.001) |
| B1 駅に近いホテルに泊まった。 | - | - | - | 9 (0.208) | 9 (0.0145) | 9 | 8 (0.001) |
| B4 駅の近くのホテルを探した。 | - | - | - | 10 (0.214) | 10 (0.0143) | 10 | 9 (0.001) |
| B5 駅に近い公園で遊んだ。 | - | - | - | 11 (0.215) | 11 (0.0141) | - | - |
| B3 駅から遠いが海に近いホテルだ。 | - | - | - | 12 (0.220) | 12 (0.0139) | - | - |
| A2 人を犬が噛んだ。 | - | - | - | 13 (0.223) | 13 (0.0137) | - | - |
| A6 犬と遊んだ人が猫に噛まれた。 | - | - | - | 14 (0.226) | 14 (0.0135) | - | - |
| A7 猫が人を噛んだ。 | - | - | - | 15 (0.227) | 15 (0.0133) | - | - |
| A5 人が犬に噛まれた。 | - | - | - | 16 (0.227) | 16 (0.0132) | - | - |
| B6 ホテルの朝食がおいしい。 | - | - | - | 17 (0.227) | 17 (0.0130) | - | - |
| A1 犬が人を噛んだ。 | - | - | - | 18 (0.228) | 18 (0.0128) | - | - |
| B2 そのホテルは駅に近い。 | - | - | - | 19 (0.230) | 19 (0.0127) | - | - |
| A3 人が犬を噛んだ。 | - | - | - | 20 (0.234) | 20 (0.0125) | - | - |

ruri-v3-310m:

| Document | Pairs | Words | Words + pairs | Vector | RRF | Top 10 by pairs | Top 10, reranker |
| --- | --- | --- | --- | --- | --- | --- | --- |
| C2 この薬は頭痛を治す。 | 頭痛/を>治す 頭痛>治す | 1 (3.22) | 2 (4.27) | 1 (0.068) | 1 (0.0325) | 2 | 1 (0.852) |
| C5 この薬を飲むと頭痛になることがある。 | - | 6 (1.32) | 6 (1.32) | 2 (0.105) | 4 (0.0313) | 5 | 6 (0.029) |
| C3 薬で頭痛を治した。 | 頭痛/を>治す 頭痛>治す | 2 (3.22) | 3 (4.27) | 3 (0.112) | 3 (0.0317) | 3 | 3 (0.575) |
| C1 頭痛を治す薬を買った。 | 治す>薬 頭痛/を>治す 頭痛>治す | 3 (2.89) | 1 (4.94) | 4 (0.117) | 2 (0.0320) | 1 | 2 (0.645) |
| C4 頭痛は治さずに放置した。薬は嫌いだ。 | 頭痛>治す | 4 (2.40) | 4 (3.40) | 5 (0.123) | 5 (0.0310) | 4 | 4 (0.178) |
| C6 頭痛に効く薬を探した。 | - | 5 (1.60) | 5 (1.60) | 6 (0.141) | 6 (0.0305) | 6 | 5 (0.086) |
| A4 犬が噛んだ人が病院に運ばれた。 | - | - | - | 7 (0.221) | 7 (0.0149) | 7 | 7 (0.001) |
| A5 人が犬に噛まれた。 | - | - | - | 8 (0.226) | 8 (0.0147) | 8 | 10 (0.001) |
| A1 犬が人を噛んだ。 | - | - | - | 9 (0.233) | 9 (0.0145) | 9 | 8 (0.001) |
| A2 人を犬が噛んだ。 | - | - | - | 10 (0.237) | 10 (0.0143) | 10 | 9 (0.001) |
| A3 人が犬を噛んだ。 | - | - | - | 11 (0.238) | 11 (0.0141) | - | - |
| B6 ホテルの朝食がおいしい。 | - | - | - | 12 (0.239) | 12 (0.0139) | - | - |
| B2 そのホテルは駅に近い。 | - | - | - | 13 (0.240) | 13 (0.0137) | - | - |
| A7 猫が人を噛んだ。 | - | - | - | 14 (0.244) | 14 (0.0135) | - | - |
| A6 犬と遊んだ人が猫に噛まれた。 | - | - | - | 15 (0.246) | 15 (0.0133) | - | - |
| B1 駅に近いホテルに泊まった。 | - | - | - | 16 (0.248) | 16 (0.0132) | - | - |
| B3 駅から遠いが海に近いホテルだ。 | - | - | - | 17 (0.250) | 17 (0.0130) | - | - |
| A8 犬が吠えた。 | - | - | - | 18 (0.253) | 18 (0.0128) | - | - |
| B4 駅の近くのホテルを探した。 | - | - | - | 19 (0.256) | 19 (0.0127) | - | - |
| B5 駅に近い公園で遊んだ。 | - | - | - | 20 (0.268) | 20 (0.0125) | - | - |

<!-- end of the output of compare -->

How to read it:

- Each vector search ranks every document, and puts the documents of the group of the query first, as the words find them: at a distance of 0.191 or less, and the others at 0.196 or more.
- The vector search does not tell the roles apart in Q1: A3, where a man bites a dog, is third with multilingual-e5-base, 0.018 behind A1, and second with ruri-v3-310m, above A1.
- The reranker does: it scores A1, A5, A2 and A4, where a dog bites a person, from 0.897 to 0.982, A3 0.726, and the documents where another animal bites, or the dog does something else, below 0.05. It ranks A5 人が犬に噛まれた, the same event in the passive, second, where the pairs miss it: its pairs are `犬/に>噛む` and `人/が>噛む`.
- C6 頭痛に効く薬を探した, the same meaning as Q3 with 効く, which no pair of the query matches, is first by the vector search with multilingual-e5-base, and sixth with ruri-v3-310m. The reranker puts it fifth, at 0.086, below C4, which does not cure, at 0.178. ruri-v3-310m puts C5, where the medicine gives a headache, second.
- In Q2, the reranker sets B1 and B2, a hotel near the station, at 0.785 and 0.781, apart from the others, at 0.018 or less. The vector search puts B4 駅の近くのホテル, with 近く, second with multilingual-e5-base, and B3, a hotel near the sea and far from the station, second with ruri-v3-310m. Top 10 by pairs puts B5, a park near the station, third, by its pairs of 駅に近い.
- RRF puts the documents that the words find first, as they get a share of both rankings, and orders them by both: in Q3 with multilingual-e5-base, C6 is third, between its first place by the vector search and its fifth by Words + pairs.
- The two last ways reorder the 10 nearest documents only. Here, these hold every document of the group of the query: with more documents, one out of the 10 nearest stays out, where RRF can bring it back by the words.

The models are under their own licenses, MIT for multilingual-e5-base and Apache-2.0 for the two of ruri-v3, sqlite-vec is under MIT or Apache-2.0, and the dictionary and the model of Lindera come with their `NOTICE.txt`. The script downloads the models, and the steps above the dictionary and the model of Lindera: none of them is in this repository.

### Check the direction of a relation

The scripts of [`examples/python/direction/`](examples/python/direction/) check one thing on more sentences: whether a way to search tells apart two documents that differ in the direction of a relation alone, who does what to whom. [`groups.jsonl`](examples/python/direction/groups.jsonl) has 300 groups of sentences, 50 for each of six kinds of relation: an action, a transfer, a cause, an order in time, a comparison and a hierarchy. A group has two entities and four sentences, each in the two directions. The first group, `action-01`:

| Sentence | One direction | The reverse |
| --- | --- | --- |
| Query | 犬が猫を追いかけた | 猫が犬を追いかけた |
| Query in another word order | 猫を犬が追いかけた | 犬を猫が追いかけた |
| Document in the wording of the query | 昨日、公園で犬が猫を追いかけた。 | 昨日、公園で猫が犬を追いかけた。 |
| Document in another wording | 昨日、公園で猫が犬に追いかけられた。 | 昨日、公園で犬が猫に追いかけられた。 |

A search is a query against the two documents of one wording: 300 groups, two queries, two directions and two wordings give 2,400 searches. A way is right when it scores the document of the direction of the query above the document of the reverse, and a tie is wrong. Choosing at random is right half of the time. The idea is that of SwitchIR (Zhanyu Wu and Richong Zhang, [When Direction Matters: Diagnosing Relational Instruction Following in Dense Retrieval](https://arxiv.org/abs/2611.15417)), with a plain sentence as the query instead of an instruction. This is not a reproduction of the paper.

[`score.py`](examples/python/direction/score.py) scores the searches by one of seven ways:

| Way | Score |
| --- | --- |
| `bm25` | Okapi BM25 on the words of Lindera with IPADIC, with k1 = 1.2 and b = 0.75 |
| `pairs-word` | The number of dependency pairs that the query and the document share, in the form `word` of the token filter `japanese_dependency_pair`, such as `犬>追いかける` |
| `pairs-particle` | The same in its form `word_particle`, such as `犬/が>追いかける` |
| `e5` | The cosine similarity of the embeddings of [intfloat/multilingual-e5-base](https://huggingface.co/intfloat/multilingual-e5-base), with the prefixes of its card |
| `ruri` | The same with [cl-nagoya/ruri-v3-310m](https://huggingface.co/cl-nagoya/ruri-v3-310m) and its prefixes for a search |
| `ruri-plain` | The same model without a prefix |
| `reranker` | The score of the cross-encoder [cl-nagoya/ruri-v3-reranker-310m](https://huggingface.co/cl-nagoya/ruri-v3-reranker-310m) |

The scripts do not load the extension: they make the words and the pairs with the Python package of Lindera, and compute BM25 themselves. The two documents of a search have the same words and the same length, so the words give a tie, whatever computes BM25. CI does not run the scripts. With the virtual environment, the dictionary and the model of [Compare with vector search](#compare-with-vector-search), from the root of the repository:

```shell
for method in bm25 pairs-word pairs-particle; do .venv/bin/python examples/python/direction/score.py $method examples/python/direction/groups.jsonl direction-scores lindera-ipadic lindera-dependency-ipadic/dependency.model; done
for method in e5 ruri ruri-plain reranker; do .venv/bin/python examples/python/direction/score.py $method examples/python/direction/groups.jsonl direction-scores; done
.venv/bin/python examples/python/direction/overall.py direction-scores
```

The models are those of `compare.py`, at the same revisions. The last command prints, for each way alone and with the pairs first (`pairs-particle` decides, and the way decides where the pairs give a tie), how many searches are right with the documents in the wording of the query, with the documents in another wording, and in all:

<!-- the output of overall -->

```text
way                                      same wording      other wording                all
bm25                                    0/1200   0.0%      0/1200   0.0%      0/2400   0.0%
pairs, then bm25                     1118/1200  93.2%     44/1200   3.7%   1162/2400  48.4%
e5                                    862/1200  71.8%    455/1200  37.9%   1317/2400  54.9%
pairs, then e5                       1174/1200  97.8%    407/1200  33.9%   1581/2400  65.9%
ruri                                  858/1200  71.5%    619/1200  51.6%   1477/2400  61.5%
pairs, then ruri                     1172/1200  97.7%    532/1200  44.3%   1704/2400  71.0%
ruri-plain                           1057/1200  88.1%    578/1200  48.2%   1635/2400  68.1%
pairs, then ruri-plain               1189/1200  99.1%    474/1200  39.5%   1663/2400  69.3%
reranker                             1036/1200  86.3%    879/1200  73.2%   1915/2400  79.8%
pairs, then reranker                 1199/1200  99.9%    706/1200  58.8%   1905/2400  79.4%
pairs alone                          1118/1200  93.2%     44/1200   3.7%   1162/2400  48.4%

the pairs on the other wording, by pattern: right / tie / reversed
  action                       right    0  tie    1  reversed   67
  action-causative             right    0  tie    0  reversed   44
  order-sakini                 right    0  tie    0  reversed   44
  cause-genin-de               right    0  tie   22  reversed   22
  order-tsuzuite               right    0  tie   22  reversed   22
  order-ato                    right    0  tie   18  reversed   18
  order-tsugi                  right    0  tie   16  reversed   16
  action-long                  right    0  tie   28  reversed   16
  transfer                     right    0  tie   60  reversed    8
  transfer-hakobu              right   44  tie    0  reversed    0
  reversed in all: 257; patterns with a reversed answer: 9 of 31
```

<!-- end of the output of overall -->

How to read it:

- The words alone are never right: every search is a tie.
- In the wording of the query, the pairs with a particle are right in 1,118 of the 1,200 searches and never choose the reverse. The other 82 are ties, in three patterns of sentences. Deciding first, they bring the vector search from 72% to 98%, and the reranker from 86% to 99.9%.
- In another wording, the pairs are right in 44 searches, give a tie in 899, and choose the reverse in 257: in the passive, the document of the reverse, 犬が猫に追いかけられた, has the pair `犬/が>追いかける` of the query 犬が猫を追いかけた. There, deciding first, they lower the vector search and the reranker, which alone is right in 73%.

[`report.py`](examples/python/direction/report.py) prints the four rates of SwitchIR for each way, also by relation and by pattern, and `complement.py`, `where_pairs_fail.py` and `pairs_rescue.py` count where the pairs and the other ways fail or help each other. Each takes the directory of the scores, as `overall.py` does. [`build.py`](examples/python/direction/build.py) makes `groups.jsonl` again from the patterns of `relations.py` and `patterns_more.py`, and checks with the dictionary that each entity is one word, and that the two directions of a sentence have the same words:

```shell
.venv/bin/python examples/python/direction/build.py lindera-ipadic lindera-dependency-ipadic/dependency.model groups.jsonl
cmp groups.jsonl examples/python/direction/groups.jsonl
```

What the check does not measure:

- The sentences are made by the author from patterns. No query of a user is among them.
- A way chooses between two documents. Nothing is ranked among many documents, as [Measuring the weights](#measuring-the-weights) does.
- Documents that differ in the direction alone favor the dependency pairs: nothing else tells them apart.

## Index dependency pairs

The example above makes the pairs itself, and keeps them in a plain table. The extension can also index them, in a table of FTS5 for each form of the pairs, next to a table of the words of the same text, as a schema of Tantivy gives each field an analyzer. Two arguments of `tokenize` make that possible ([Create table using FTS5 with Lindera tokenizer](#create-table-using-fts5-with-lindera-tokenizer)): `config`, which gives each table a configuration file of its own, and `query any`, with which a string of a query finds the documents with any of its tokens.

Two configurations make the pairs with IPADIC: [`resources/lindera-dependency-pairs.yml`](resources/lindera-dependency-pairs.yml), whose pairs are of the form `頭痛>治す`, and [`resources/lindera-dependency-pairs-particle.yml`](resources/lindera-dependency-pairs-particle.yml), whose pairs are of the form `頭痛/を>治す`. Each puts the token filter `japanese_dependency_pair` after `japanese_dependency`, so the extension has to be built with the dependency filter and its model for IPADIC. The archives of the releases are built without them.

```sh
% cargo build --features=embed-ipadic,embed-dependency-ipadic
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

- With `query any`, FTS5 takes the tokens of a string as synonyms of one term: for its IDF, it counts the documents with any of them, and a document scores by how many of them it has, whichever they are. An OR of the bunsetsu of the query, as the example above writes it, scores each word with an IDF of its own.
- The limits of the example hold: the passive (A5 has `犬/に>噛む`), the negation (C4), a pair that raises a document without a word of the query (B5, and A7 above A3), and other words of the same meaning (B4 and C6 have no pair of their queries).
- The weights of the statement, the pairs once and the pairs with a particle twice, order the documents of the example, whose groups are on different subjects. On JQaRA, whose candidates of a question are on its subject, nearly every candidate has a word of the question, so the words of `query any` score near 0, and no weight of the pairs helps ([Measuring the weights](#measuring-the-weights)). To rank documents on one subject, the example above, with an OR of the bunsetsu and a constant for each pair, does better.
- The statements and the query give this output with SQLite 3.46.1 and with 3.54.1, the version that rusqlite bundles.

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

Run the tests of the library of the examples in Rust, which reads their documents and queries:

```sh
% make test-examples
```

Compare the output of the example of [Search with dependency pairs](#search-with-dependency-pairs), with IPADIC, with the one above. The extension in `target/debug` has to be built with `embed-ipadic`, as `make dependency-pairs` builds it:

```sh
% make check-dependency-pairs
```

Run the statements and the query of [Index dependency pairs](#index-dependency-pairs), and compare the output with the one above. The extension in `target/debug` has to be built with `embed-ipadic` and `embed-dependency-ipadic`:

```sh
% cargo build --features=embed-ipadic,embed-dependency-ipadic
% make check-dependency-pair-indexes
```

## Lint

Run clippy on all targets, with the features of `make test` and then with those of `make test-features`, on the package `e2e`, and on the examples in Rust, and check the documentation with rustdoc, all with warnings as errors, as CI does:

```sh
% make lint
% make lint-features
% make lint-e2e
% make lint-examples
% make check-docs
```
