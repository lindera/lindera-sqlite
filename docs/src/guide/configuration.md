# Configuration

A table of `lindera_tokenizer` needs two things: a dictionary, and a Lindera configuration file that names it.

## Get a dictionary

Download a dictionary from the [release of Lindera](https://github.com/lindera/lindera/releases) whose version matches the extension, and unpack it. For IPADIC:

```sh
curl -fsSL -O https://github.com/lindera/lindera/releases/download/v7.5.0/lindera-ipadic-7.5.0.zip
unzip lindera-ipadic-7.5.0.zip
```

In PowerShell on Windows:

```powershell
curl.exe -fsSL -O https://github.com/lindera/lindera/releases/download/v7.5.0/lindera-ipadic-7.5.0.zip
tar -xf lindera-ipadic-7.5.0.zip
```

The archive unpacks into the directory `lindera-ipadic`. The release has these dictionaries, each in an archive `<name>-7.5.0.zip`:

| Name | Language | Dictionary | Archive | Unpacked |
| --- | --- | --- | --- | --- |
| `lindera-ipadic` | Japanese | IPADIC | 11 MB | 48 MB |
| `lindera-ipadic-neologd` | Japanese | IPADIC NEologd, with many new words and names | 142 MB | 737 MB |
| `lindera-unidic` | Japanese | UniDic | 46 MB | 199 MB |
| `lindera-unidic-cwj` | Japanese | UniDic for written Japanese | 744 MB | 1305 MB |
| `lindera-unidic-csj` | Japanese | UniDic for spoken Japanese | 758 MB | 1327 MB |
| `lindera-jumandic` | Japanese | JUMAN | 22 MB | 131 MB |
| `lindera-sudachidict` | Japanese | SudachiDict | 131 MB | 592 MB |
| `lindera-ko-dic` | Korean | ko-dic | 20 MB | 86 MB |
| `lindera-cc-cedict` | Chinese | CC-CEDICT | 7 MB | 23 MB |
| `lindera-jieba` | Chinese | Jieba | 15 MB | 51 MB |

The dictionaries split text into words of different lengths, and give different details for each word. The [documentation of Lindera](https://lindera.github.io/lindera/concepts/dictionaries.html) describes them.

## Write the configuration file

A configuration file is a YAML file, for example `lindera.yml`, that names the directory of the dictionary:

```yaml
segmenter:
  mode: "normal"
  dictionary: "/path/to/lindera-ipadic"
```

A relative path in the file is resolved against the working directory of the process that uses the table, not against the directory of the file.

The [documentation of Lindera](https://lindera.github.io/lindera/lindera-analysis/configuration.html) lists every key of the file. The sections below show those that matter most for a search.

### Split compound words

With `mode: "decompose"`, long compound words are split into their parts, so that a search for 空港 finds 関西国際空港:

| `mode` | Tokens of 関西国際空港で買った |
| --- | --- |
| `"normal"` | 関西国際空港 で 買っ た |
| `"decompose"` | 関西 国際 空港 で 買っ た |

### Filter the tokens

Character filters change the text before it is split, and token filters change, merge, or drop the tokens. This file normalizes the characters, turns the words into their base forms, and drops particles, auxiliary verbs, and punctuation:

```yaml
segmenter:
  mode: "normal"
  dictionary: "/path/to/lindera-ipadic"

character_filters:
  - kind: "unicode_normalize"
    args:
      kind: "nfkc"

token_filters:
  - kind: "japanese_base_form"
  - kind: "japanese_stop_tags"
    args:
      tags:
        - "助詞,格助詞,一般"
        - "助詞,格助詞,引用"
        - "助詞,格助詞,連語"
        - "助詞,係助詞"
        - "助詞,副助詞"
        - "助詞,並立助詞"
        - "助詞,接続助詞"
        - "助詞,終助詞"
        - "助詞,副助詞／並立助詞／終助詞"
        - "助詞,連体化"
        - "助詞,副詞化"
        - "助詞,特殊"
        - "助動詞"
        - "記号,一般"
        - "記号,読点"
        - "記号,句点"
        - "記号,空白"
        - "記号,括弧開"
        - "記号,括弧閉"
```

| Configuration | Tokens of 彼はｶﾒﾗを買った。 |
| --- | --- |
| Without the filters | 彼 は ｶﾒﾗ を 買っ た 。 |
| With the filters | 彼 カメラ 買う |

A tag has to name the part of speech with all of its subcategories: `助詞` alone drops no word of IPADIC.

The filters run in the order of the file. The [list of the filters](https://lindera.github.io/lindera/lindera-analysis/filters.html) is in the documentation of Lindera.

[`resources/`](https://github.com/lindera/lindera-sqlite/tree/main/resources) in the repository has a configuration for each dictionary, with token filters made for its parts of speech:

| Dictionary | Configuration |
| --- | --- |
| IPADIC | `resources/lindera.yml` |
| UniDic | `resources/lindera-unidic.yml` |
| JUMAN | `resources/lindera-jumandic.yml` |
| ko-dic | `resources/lindera-ko-dic.yml` |
| CC-CEDICT | `resources/lindera-cc-cedict.yml` |
| Jieba | `resources/lindera-jieba.yml` |

These files name dictionaries that are [embedded in the extension](embedded_dictionaries.md), such as `embedded://ipadic`: with a downloaded one, copy the file, and change its line `dictionary:` to the directory.

### Convert numbers

`resources/lindera.yml` converts a number in kanji to Arabic numerals with the filter `japanese_number`, so that a query in either form finds the other. It leaves the counter of a number, such as 本 or 年, a token of its own:

| Text | Tokens |
| --- | --- |
| 三十五本 | 35 本 |
| 35本 | 35 本 |
| 二千二十六年 | 2026 年 |
| 百二十三 | 123 |

The query 35本 finds 三十五本, and so does the phrase `"35本"`; 35 alone finds both. `japanese_number` converts a token only when all of its characters are numbers, so the filter `japanese_compound_word` before it joins the numbers alone, without their counters. Up to 7.4.3, the configuration joined the counters too, and a number with a counter, such as 三十五本, stayed as it was.

The conversion has limits:

- Two numbers side by side are read as one: 二三日, a few days, becomes 23 and 日.
- 万 with no number before it is ten thousand: 万円 becomes 10000 and 円.
- The query 十分 is 十 and the counter 分, ten minutes, which become 10 and 分, and it does not find 十分な説明, whose 十分 is a word that is not a number.
- The counter is a token of its own: the query 本, a book, also finds 3本.
- Some words of IPADIC with a number in kanji, such as the months 三月 and 十二月, and 一つ, are words of their own, not numbers, and stay as they are: the query 3月, which is 3 and 月, does not find 三月.

### Ignore case and symbols

`resources/lindera.yml` lowers the case of the letters with the filter `lowercase`, and removes the ASCII symbols, and the punctuation beside them, with the filters `mapping` and `length`, so that `lindera` finds Lindera, and a document is not found by a comma alone:

| Text | Tokens |
| --- | --- |
| Linderaを使う | lindera 使う |
| 東京，大阪 | 東京 大阪 |
| 本当！？ | 本当 |
| 面白い（笑）。 | 面白い 笑 |
| 3.5本 | 3 5 本 |

The queries `lindera` and `LINDERA` find Linderaを使う. With `query any`, the query `"東京,大阪"` does not find a document that has only the comma of it. IPADIC gives the ASCII symbols, and so the full-width ones that `unicode_normalize` turns into them, such as ， and ？, the part of speech of words such as 検索, so `japanese_stop_tags` cannot remove them alone: `mapping` empties their tokens, and `length` removes the empty ones. Up to 7.4.3, the configuration kept the case and these symbols.

This has limits too:

- Names that differ only in their symbols become the same: C++ and C# both become c, even as words of a [user dictionary](#add-words-of-your-own). To tell them apart, take `+` and `#` out of `mapping`.
- The filter `lowercase` runs after the text is split, so a word that IPADIC has with an uppercase letter is split otherwise in lowercase: Tシャツ is one token, and tシャツ is t and シャツ, so neither finds the other.
- The other symbols that IPADIC does not have, such as € and ♪, stay tokens.
- A query of a symbol that is removed has no token. `東京 "&" 大阪` finds the documents with 東京 and 大阪, but `東京 AND "&" AND 大阪` finds nothing, as with any word that the configuration removes: leave such words out of an `AND`.

### Add words of your own

`user_dictionary` names a CSV file with words that the dictionary does not have, one word to a line, with its part of speech and its reading:

```csv
東京スカイツリー,カスタム名詞,トウキョウスカイツリー
```

```yaml
segmenter:
  mode: "normal"
  dictionary: "/path/to/lindera-ipadic"
  user_dictionary: "/path/to/user.csv"
```

| Configuration | Tokens of 東京スカイツリーへ行く |
| --- | --- |
| Without `user_dictionary` | 東京 スカイ ツリー へ 行く |
| With `user_dictionary` | 東京スカイツリー へ 行く |

The value is the path itself, as a string. Lindera ignores any other value, such as a mapping with `path` and `kind`, without an error. See [User Dictionary](https://lindera.github.io/lindera/concepts/user_dictionary.html) in the documentation of Lindera for the format of the file.

## Name the configuration file

A table finds its configuration file in one of two ways.

The argument `config` of `tokenize` names it in the table:

```sql
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
```

Or the environment variable `LINDERA_CONFIG_FILE` names it, for each table without `config`:

```sh
export LINDERA_CONFIG_FILE=/path/to/lindera.yml
```

```sql
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = 'lindera_tokenizer');
```

A table looks in this order:

1. The argument `config` of its `tokenize`
2. The environment variable `LINDERA_CONFIG_FILE`
3. Otherwise, the table can be neither made nor used: SQLite says `error in tokenizer constructor`

The value of `tokenize` is kept in the schema of the database, so `config` goes with the table: every process that opens the database reads the same file, as long as the path holds from its working directory. The variable has to be set in every process that opens the database, to the same file, or a query is tokenized otherwise than the index was. Prefer `config`.

The former name of the variable, `LINDERA_CONFIG_PATH`, still works with Lindera 7, which prints a warning on the standard error; Lindera 8 removes it.

## When a change takes effect

A connection builds the tokenizer of a table from the configuration file when it first uses the table, and keeps it until the connection closes. After a change of the configuration file, of the dictionary, or of the user dictionary, open the database again.

An index holds the tokens of the configuration that it was made with, and a query is tokenized with the configuration of now. After a change that changes the tokens, rebuild the index of each table with the `rebuild` command of FTS5:

```sql
INSERT INTO docs(docs) VALUES('rebuild');
```
