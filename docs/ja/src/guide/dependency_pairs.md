# 係り受けのペア

トークンフィルター `japanese_dependency` が見つける係り受け（[係り受け解析](dependency.md)）を使うと、検索の文書に順位を付けられます。クエリと同じ関係で単語が結び付いている文書が先に並びます。関係は単語のペアで、文節の単語と、その文節が係る文節の単語を組にしたものです。「頭痛を治す」からは `頭痛>治す` が、助詞を付けると `頭痛/を>治す` ができます。

ペアで検索する方法は 2 つあります。リポジトリの例のように、アプリケーションがペアを作って自分の表に入れる方法と、単語の表と並べた FTS5 の表に、拡張がペアを索引する方法です。

## 例

ペアは `lindera_tokenizer` を通して単語の表の索引に届けられないので、例は自分で Lindera を呼んでペアを作り、自分の表に入れます。[`examples/README.md`](https://github.com/lindera/lindera-sqlite/blob/main/examples/README.md) が例の一覧で、各例の README に、実行の仕方と、出力とその読み方があります。

| 例 | 示すこと |
| --- | --- |
| [係り受けのペアでの検索](https://github.com/lindera/lindera-sqlite/blob/main/examples/rust/README.md) | Rust で、同じ索引に 5 通りのクエリを流します。3 通りは単語だけ、2 通りはペアを使います。IPADIC と [UniDic](https://github.com/lindera/lindera-sqlite/blob/main/examples/rust/README.md#with-unidic) で流します |
| [ベクトル検索との比較](https://github.com/lindera/lindera-sqlite/blob/main/examples/python/README.md) | Python で、単語とペアを、sqlite-vec のベクトル検索、Reciprocal Rank Fusion、reranker と並べます |
| [関係の向きの確認](https://github.com/lindera/lindera-sqlite/blob/main/examples/python/direction/README.md) | Python で、関係の向きだけが違う 2 つの文書を各方法が見分けるかを、300 組の文で確かめます |
| [Web アプリケーションでの Wikinews の検索](https://github.com/lindera/lindera-sqlite/blob/main/examples/wikinews/README.md) | ブラウザーで、日本語版 Wikinews の記事を、キーワード、sqlite-vec のベクトル、その 2 つのハイブリッドで検索します。ペアの切り替えがあり、ペアは拡張が索引します |

1 つ目の例を IPADIC で流すには、リポジトリのルートで、辞書を組み込んだ拡張をビルドし、例を実行します。例のパッケージ `examples/rust` は、辞書と係り受けのフィルターのモデルを自分の feature として持ちます。

```sh
make debug FEATURES=embed-ipadic
LINDERA_SQLITE_LIB_DIR=$PWD/target/debug cargo run --manifest-path examples/rust/Cargo.toml --bin dependency_pairs --features=embed-ipadic,embed-dependency-ipadic
```

例の方法 OR + pairs の重み（助詞のないペアに 1、助詞のあるペアに 0.05）は、日本語のクイズの問題のデータセットで計測したものです。[重みの計測](measuring_weights.md)を参照してください。

## ペアの索引

拡張は、ペアの形ごとの FTS5 の表に、同じテキストの単語の表と並べてペアを索引することもできます。Tantivy のスキーマがフィールドごとにアナライザーを持つのと同じ形です。これには `tokenize` の 2 つの引数を使います（[FTS5 での全文検索](fts5.md#表の作成)）。表ごとに設定ファイルを指定する `config` と、クエリの文字列がどれかのトークンを持つ文書を見つける `query any` です。

IPADIC でペアを作る設定は 2 つあります。ペアが `頭痛>治す` の形になる [`resources/lindera-dependency-pairs.yml`](https://github.com/lindera/lindera-sqlite/blob/main/resources/lindera-dependency-pairs.yml) と、`頭痛/を>治す` の形になる [`resources/lindera-dependency-pairs-particle.yml`](https://github.com/lindera/lindera-sqlite/blob/main/resources/lindera-dependency-pairs-particle.yml) です。どちらも `japanese_dependency` の後にトークンフィルター `japanese_dependency_pair` を置き、組み込みの辞書と組み込みのモデルを指定しているので、下の文をそのまま流すには、その 2 つを組み込んで拡張をビルドします（[辞書の組み込み](embedded_dictionaries.md)）。

```sh
make build FEATURES=embed-ipadic,embed-dependency-ipadic
```

リリースの拡張では、ファイルを写し、行 `dictionary:` と `model:` を、ダウンロードした辞書とモデルのディレクトリに変えます。

表 `docs` がテキストを持ち、FTS5 の表 3 つがそれぞれの設定でそれを索引します（`content = 'docs'`）。トリガーが 3 つの表を `docs` に合わせ続けます。相対パスはリポジトリのルートから通ります。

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

クエリは FTS5 の文字列 `?1` で、`"犬が人を噛んだ"` のように、クエリのテキスト全体を二重引用符で囲みます。各表は自分の設定で文字列を解析するので、文字列は `docs_words` ではクエリの単語に、`docs_pairs` と `docs_particles` ではそのペアになります。`query any` により、各表はそのどれかを持つ文書を見つけます。1 つの文で値を足し、助詞のあるペアの値は 2 倍にします。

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

例の文書とクエリ（[`examples/documents.tsv`](https://github.com/lindera/lindera-sqlite/blob/main/examples/documents.tsv) と [`examples/queries.tsv`](https://github.com/lindera/lindera-sqlite/blob/main/examples/queries.tsv)）で、テスト `dependency_pair_indexes` が上の文とクエリを流すと、次のように表示されます。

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

読み方:

- 各クエリは、どれかの単語を持つ文書をすべて見つけ、ペアは並べ替えるだけです。Q1 はグループ A の 8 文書を、Q2 と Q3 はそれぞれのグループの 6 文書を見つけます。
- Q1 では、A1 と A2 がクエリの助詞のあるペア `犬/が>噛む` と `人/を>噛む` の両方を持ち、先に並びます。人が犬を噛む A3 は、助詞のないペアを持ちますが助詞のあるペアは持たず、5 番目です。
- Q2 では、B1 がクエリの 3 つのペアを持ちます。B5「駅に近い公園で遊んだ」は `駅/に>近い` で 3 番目になり、単語はすべて持つが助詞のあるペアを持たない B3 より上です。
- Q3 では、C1、C3、C2 が `頭痛/を>治す` を持ちます。治さない C4 は `頭痛>治す` を持ち、その次です。

注意:

- `query any` では、FTS5 は文字列のトークンを 1 つの語の同義語として扱います。IDF にはどれかを持つ文書の数を数え、文書の値は、どれかによらず、いくつ持つかで決まります。例のように文節を OR でつなぐと、単語ごとに別の IDF で値が付きます。
- 例の限界はここでも同じです。受け身（A5 は `犬/に>噛む` を持つ）、否定（C4）、クエリの単語のない文書を上げるペア（B5、また A3 より上の A7）、同じ意味の別の単語（B4 と C6 はクエリのペアを持たない）です。
- 文の重み（ペアを 1 倍、助詞のあるペアを 2 倍）は、グループごとに話題の違う例の文書を並べるものです。問題ごとの候補がその話題についての JQaRA では、ほぼどの候補も問題の単語を持つので、`query any` の単語の値は 0 に近くなり、ペアにどの重みを付けても順位は良くなりません（[重みの計測](measuring_weights.md)）。1 つの話題の文書を並べるには、文節の OR とペアごとの定数を使う例の方が向いています。
- 文とクエリは、SQLite 3.46.1 と、rusqlite が組み込む 3.55.0 で、この出力になります。
