# FTS5 での全文検索

拡張は、SQLite の全文検索 [FTS5](https://www.sqlite.org/fts5.html) にトークナイザーを追加します。表、クエリ、順位付けは、すべて FTS5 のものです。このページでは、トークナイザーで何が変わるかを示します。例では拡張を読み込み、[クイックスタート](quickstart.md)の設定ファイルを使います。

## 表の作成

FTS5 の表のオプション `tokenize` に、トークナイザーの名前と、それに続く引数を書きます。

```sql
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
```

| 引数 | 働き |
| --- | --- |
| `config <path>` | 表の設定ファイル。相対パスはプロセスの作業ディレクトリから読みます。省くと、`LINDERA_CONFIG_FILE` が指定するファイルを使います。[設定](configuration.md#設定ファイルの指定)を参照 |
| `query any` | クエリの文字列が、そのトークンを並べたフレーズではなく、どれかのトークンを持つ文書を見つけます。[どれかのトークン](#どれかのトークン)を参照 |

`tokenize` の値はデータベースのスキーマに残るので、表はいつ開いても同じ引数で分かち書きされます。引数が誤っているか、設定を読み込めないと、`CREATE VIRTUAL TABLE` は `error in tokenizer constructor` で失敗し、原因はプロセスの標準エラーに出ます。[トラブルシューティング](troubleshooting.md)を参照してください。

表のどの列も、同じトークナイザーで分かち書きされます。別の設定で分かち書きするには、別の表を作ります。

## 文書の追加

```sql
INSERT INTO docs(rowid, body) VALUES
  (1, '関西国際空港限定トートバッグを買った。'),
  (2, '東京国際空港で限定のお土産を買った。'),
  (3, '関西の空港から東京へ飛んだ。'),
  (4, '大阪で全文検索の実験をした。');
```

オプション `content` と `content_rowid` と、索引を合わせ続けるトリガーを使うと、ほかの表の行を索引に入れることもできます。SQLite のドキュメントの [External Content Tables](https://www.sqlite.org/fts5.html#external_content_tables) と、同じテキストに FTS5 の表を 3 つ作る例の[係り受けのペア](dependency_pairs.md#ペアの索引)を参照してください。

## 検索

`MATCH` には FTS5 のクエリを書きます。クエリの文字列は、文書と同じ設定で、表のトークナイザーが分かち書きします。

トークンが複数の単語になる文字列は、それらを順に並べたフレーズとして見つけます。

```sql
.headers on
SELECT rowid, body FROM docs WHERE docs MATCH '国際空港';
```

```text
rowid|body
2|東京国際空港で限定のお土産を買った。
```

「国際空港」はトークン「国際」と「空港」で、2 つ目の文書にこの順にあります。1 つ目の文書では「関西国際空港」が 1 つのトークンなので、見つかりません。

空白で区切った文字列は、すべてを持つ文書を見つけ、`OR` はどれかを持つ文書を見つけます。

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '東京 空港' ORDER BY rank;
```

```text
rowid|body
3|関西の空港から東京へ飛んだ。
2|東京国際空港で限定のお土産を買った。
```

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '東京 OR 限定' ORDER BY rank;
```

```text
rowid|body
2|東京国際空港で限定のお土産を買った。
1|関西国際空港限定トートバッグを買った。
3|関西の空港から東京へ飛んだ。
```

文字列の後に `*` を付けると、その文字列で始まるトークンを見つけます。

```sql
SELECT rowid, body FROM docs WHERE docs MATCH '関西*' ORDER BY rank;
```

```text
rowid|body
1|関西国際空港限定トートバッグを買った。
3|関西の空港から東京へ飛んだ。
```

列の指定、`NEAR`、`NOT`、文字列の引用符などは、FTS5 の[クエリの構文](https://www.sqlite.org/fts5.html#full_text_query_syntax)にあります。

## 順位付け

`ORDER BY rank` で、よく一致するものが先に並びます。`rank` の既定は `bm25()` で、よく一致するほど小さい値になります。

```sql
SELECT rowid, bm25(docs) AS score FROM docs WHERE docs MATCH '空港' ORDER BY score;
```

```text
rowid|score
3|-1.02200488997555e-06
2|-9.0280777537797e-07
```

値がこれほど小さいのは、「空港」が 4 つの文書の半分の 2 つにあり、BM25 の IDF が 0 を超えないので、FTS5 がとても小さい数で置き換えるためです。それでも文書の順位は付きます。単語を持つ文書の割合が小さい大きな表では、値も大きくなります。

## 一致した語の強調

トークナイザーは各トークンのテキストの中の位置を FTS5 に渡すので、`highlight()` と `snippet()` で一致した単語に印を付けられます。

```sql
SELECT rowid, highlight(docs, 0, '[', ']') AS body FROM docs WHERE docs MATCH '空港' ORDER BY rank;
```

```text
rowid|body
3|関西の[空港]から東京へ飛んだ。
2|東京国際[空港]で限定のお土産を買った。
```

## トークンの確認

拡張には分かち書きをする関数がありません。[`fts5vocab`](https://www.sqlite.org/fts5.html#the_fts5vocab_virtual_table_module) の表で、索引からトークンを読み出します。

```sql
CREATE VIRTUAL TABLE docs_tokens USING fts5vocab(docs, instance);
SELECT group_concat(term, ' ') AS tokens
FROM (SELECT term FROM docs_tokens WHERE doc = 3 ORDER BY offset);
```

```text
tokens
関西 の 空港 から 東京 へ 飛ん だ 。
```

あるテキストのトークンを見るには、同じ設定の表にテキストを入れ、同じように読み出します。

## どれかのトークン

`query any` を付けると、クエリの文字列は、そのどれかのトークンを持つ文書を見つけます。トークナイザーが、文字列のトークンを互いの同義語として、1 つの位置で FTS5 に渡すためです。質問のような、文になっている文字列に向けたものです。

```sql
CREATE VIRTUAL TABLE docs_any USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml' query any");
INSERT INTO docs_any(rowid, body) SELECT rowid, body FROM docs;
SELECT rowid, body FROM docs_any WHERE docs_any MATCH '東京の空港' ORDER BY rank;
```

```text
rowid|body
3|関西の空港から東京へ飛んだ。
2|東京国際空港で限定のお土産を買った。
4|大阪で全文検索の実験をした。
```

`query any` がなければ「東京の空港」はフレーズで、これを持つ文書はありません。あると、4 つ目の文書が「の」で見つかります。[設定](configuration.md#トークンのフィルター)の例のように助詞を除く設定にすると、こうした単語はクエリに入りません。

文字列の IDF には、FTS5 はどれかのトークンを持つ文書の数を数え、文書の値は、どのトークンかによらず、いくつ持つかで決まります。アプリケーションが単語を `OR` でつないだクエリでは、単語ごとに別の IDF で値が付きます。[係り受けのペア](dependency_pairs.md#ペアの索引)では、単語のペアをトークンにする表で `query any` を使います。

`query any` が変えるのはクエリだけです。文書は、ないときと同じように索引に入ります。
