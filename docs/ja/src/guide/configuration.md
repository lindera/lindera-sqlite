# 設定

`lindera_tokenizer` の表には、辞書と、その辞書を指定した Lindera の設定ファイルが必要です。

## 辞書のダウンロード

拡張と同じ版の [Lindera のリリース](https://github.com/lindera/lindera/releases)から辞書をダウンロードして展開します。IPADIC の例を示します。

```sh
curl -fsSL -O https://github.com/lindera/lindera/releases/download/v7.4.3/lindera-ipadic-7.4.3.zip
unzip lindera-ipadic-7.4.3.zip
```

Windows の PowerShell では、次のようにします。

```powershell
curl.exe -fsSL -O https://github.com/lindera/lindera/releases/download/v7.4.3/lindera-ipadic-7.4.3.zip
tar -xf lindera-ipadic-7.4.3.zip
```

展開すると、ディレクトリ `lindera-ipadic` ができます。リリースには次の辞書があり、ファイル名はどれも `<名前>-7.4.3.zip` です。

| 名前 | 言語 | 辞書 | zip の大きさ | 展開後の大きさ |
| --- | --- | --- | --- | --- |
| `lindera-ipadic` | 日本語 | IPADIC | 11 MB | 48 MB |
| `lindera-ipadic-neologd` | 日本語 | IPADIC NEologd（新語と固有名詞が多い） | 142 MB | 737 MB |
| `lindera-unidic` | 日本語 | UniDic | 46 MB | 199 MB |
| `lindera-unidic-cwj` | 日本語 | 書き言葉用の UniDic | 744 MB | 1305 MB |
| `lindera-unidic-csj` | 日本語 | 話し言葉用の UniDic | 758 MB | 1327 MB |
| `lindera-jumandic` | 日本語 | JUMAN | 22 MB | 131 MB |
| `lindera-sudachidict` | 日本語 | SudachiDict | 131 MB | 592 MB |
| `lindera-ko-dic` | 韓国語 | ko-dic | 20 MB | 86 MB |
| `lindera-cc-cedict` | 中国語 | CC-CEDICT | 7 MB | 23 MB |
| `lindera-jieba` | 中国語 | Jieba | 15 MB | 51 MB |

単語の区切り方と、単語ごとの詳細の内容は、辞書によって違います。それぞれの説明は [Lindera のドキュメント](https://lindera.github.io/lindera/ja/concepts/dictionaries.html)にあります。

## 設定ファイルの作成

設定ファイルは、辞書のディレクトリを指定した YAML ファイルです。名前は `lindera.yml` などとします。

```yaml
segmenter:
  mode: "normal"
  dictionary: "/path/to/lindera-ipadic"
```

ファイルの中の相対パスは、表を使うプロセスの作業ディレクトリから解決されます。設定ファイルのあるディレクトリからではありません。

設定できるキーの一覧は [Lindera のドキュメント](https://lindera.github.io/lindera/ja/lindera-analysis/configuration.html)にあります。以下では、検索の結果に大きく影響するものを説明します。

### 複合語の分割

`mode: "decompose"` にすると、長い複合語が構成要素に分かれます。「空港」で「関西国際空港」を検索できるようになります。

| `mode` | 「関西国際空港で買った」のトークン |
| --- | --- |
| `"normal"` | 関西国際空港 で 買っ た |
| `"decompose"` | 関西 国際 空港 で 買っ た |

### トークンのフィルター

文字フィルターは分かち書きの前のテキストを変え、トークンフィルターは分かち書きの後のトークンを変えたり、まとめたり、除いたりします。次のファイルは、文字を正規化し、単語を基本形に変え、助詞と助動詞と句読点を除きます。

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

| 設定 | 「彼はｶﾒﾗを買った。」のトークン |
| --- | --- |
| フィルターなし | 彼 は ｶﾒﾗ を 買っ た 。 |
| フィルターあり | 彼 カメラ 買う |

タグには、品詞を細分類まで全部書きます。`助詞` だけでは、IPADIC の単語は 1 つも除かれません。

フィルターはファイルに書いた順に実行されます。[フィルターの一覧](https://lindera.github.io/lindera/ja/lindera-analysis/filters.html)は Lindera のドキュメントにあります。

リポジトリの [`resources/`](https://github.com/lindera/lindera-sqlite/tree/main/resources) には、辞書ごとの設定ファイルがあり、その辞書の品詞に合わせたトークンフィルターが入っています。

| 辞書 | 設定ファイル |
| --- | --- |
| IPADIC | `resources/lindera.yml` |
| UniDic | `resources/lindera-unidic.yml` |
| JUMAN | `resources/lindera-jumandic.yml` |
| ko-dic | `resources/lindera-ko-dic.yml` |
| CC-CEDICT | `resources/lindera-cc-cedict.yml` |
| Jieba | `resources/lindera-jieba.yml` |

これらのファイルは、`embedded://ipadic` のように[拡張に組み込んだ辞書](embedded_dictionaries.md)を指定しています。ダウンロードした辞書で使うときは、ファイルを写し、行 `dictionary:` を辞書のディレクトリに変えます。

### 数の変換

`resources/lindera.yml` は、フィルター `japanese_number` で漢数字を算用数字に変えます。どちらの書き方のクエリでも、もう一方が見つかるようにするためです。数に付く助数詞（本、年 など）は、別のトークンのまま残します。

| テキスト | トークン |
| --- | --- |
| 三十五本 | 35 本 |
| 35本 | 35 本 |
| 二千二十六年 | 2026 年 |
| 百二十三 | 123 |

クエリ「35本」で「三十五本」が見つかり、フレーズ `"35本"` でも見つかります。「35」だけでも両方が見つかります。`japanese_number` は、すべての文字が数のトークンだけを変えるので、その前のフィルター `japanese_compound_word` は、助数詞を含めずに数だけをまとめます。7.4.3 までの設定は助数詞もまとめていたので、「三十五本」のような助数詞の付いた数は変わりませんでした。

この変換には限界があります。

- 並んだ 2 つの数は 1 つの数として読まれます。「二三日」（数日）は 23 と 日 になります。
- 前に数のない「万」は 1 万として読まれます。「万円」は 10000 と 円 になります。
- クエリ「十分」は 十 と助数詞の 分（10 分間）に分かれて 10 と 分 になり、「十分な説明」は見つかりません。この「十分」は数ではない 1 語だからです。
- 助数詞は別のトークンなので、書籍の意味のクエリ「本」で「3本」も見つかります。
- 漢数字を含む語のうち、月の「三月」「十二月」や「一つ」のように IPADIC が 1 語として持つものは、数ではないのでそのまま残ります。クエリ「3月」は 3 と 月 になり、「三月」は見つかりません。

### 大文字と小文字、記号の扱い

`resources/lindera.yml` は、フィルター `lowercase` で文字を小文字にし、フィルター `mapping` と `length` で、ASCII の記号と、それに続く句読点や括弧を除きます。`lindera` で「Lindera」が見つかるようにし、コンマだけの一致で文書が見つからないようにするためです。

| テキスト | トークン |
| --- | --- |
| Linderaを使う | lindera 使う |
| 東京，大阪 | 東京 大阪 |
| 本当！？ | 本当 |
| 面白い（笑）。 | 面白い 笑 |
| 3.5本 | 3 5 本 |

クエリ `lindera` でも `LINDERA` でも「Linderaを使う」が見つかります。`query any` を付けた表でも、クエリ `"東京,大阪"` で、コンマだけが一致する文書は見つかりません。IPADIC は、ASCII の記号と、`unicode_normalize` が ASCII に変える全角の記号（，や？など）に、「検索」のような単語と同じ品詞を付けるので、`japanese_stop_tags` では記号だけを除けません。そこで、`mapping` で記号のトークンを空にし、`length` で空のトークンを除きます。7.4.3 までの設定では、大文字とこれらの記号がそのまま残りました。

この扱いにも限界があります。

- 記号だけが違う名前は同じになります。「C++」も「C#」も c になり、[ユーザー辞書](#独自の単語の追加)に登録しても変わりません。区別するには、`mapping` から `+` と `#` を外します。
- フィルター `lowercase` はテキストを分けた後に働くので、IPADIC が大文字で持つ単語は、小文字で書くと分かれ方が変わります。「Tシャツ」は 1 つのトークンで、「tシャツ」は t と シャツ になり、互いに見つかりません。
- IPADIC にないそのほかの記号（€ や ♪ など）は、トークンとして残ります。
- 除いた記号だけの語にはトークンがありません。`東京 "&" 大阪` は「東京」と「大阪」を含む文書を見つけますが、`東京 AND "&" AND 大阪` では何も見つかりません。設定が除くほかの単語でも同じです。そうした語は `AND` でつながないでください。

### 独自の単語の追加

`user_dictionary` には、辞書にない単語を書いた CSV ファイルを指定します。1 行に 1 語で、品詞と読みを付けます。

```csv
東京スカイツリー,カスタム名詞,トウキョウスカイツリー
```

```yaml
segmenter:
  mode: "normal"
  dictionary: "/path/to/lindera-ipadic"
  user_dictionary: "/path/to/user.csv"
```

| 設定 | 「東京スカイツリーへ行く」のトークン |
| --- | --- |
| `user_dictionary` なし | 東京 スカイ ツリー へ 行く |
| `user_dictionary` あり | 東京スカイツリー へ 行く |

値はパスそのものを文字列で書きます。`path` と `kind` を持つマッピングのような、それ以外の値は、Lindera がエラーを出さずに無視します。ファイルの形式は Lindera のドキュメントの[ユーザー辞書](https://lindera.github.io/lindera/ja/concepts/user_dictionary.html)にあります。

## 設定ファイルの指定

表が設定ファイルを見つける方法は 2 つあります。

`tokenize` の引数 `config` で、表に指定します。

```sql
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = "lindera_tokenizer config 'lindera.yml'");
```

または、`config` のない表のために、環境変数 `LINDERA_CONFIG_FILE` で指定します。

```sh
export LINDERA_CONFIG_FILE=/path/to/lindera.yml
```

```sql
CREATE VIRTUAL TABLE docs USING fts5(body, tokenize = 'lindera_tokenizer');
```

表は次の順に探します。

1. `tokenize` の引数 `config`
2. 環境変数 `LINDERA_CONFIG_FILE`
3. どちらもなければ、表を作ることも使うこともできません。SQLite は `error in tokenizer constructor` を返します

`tokenize` の値はデータベースのスキーマに残るので、`config` は表と一緒に移ります。データベースを開くどのプロセスも、作業ディレクトリからそのパスが通る限り、同じファイルを読みます。環境変数は、データベースを開くどのプロセスでも同じファイルに設定する必要があり、違うとクエリが索引と違う分かち書きになります。`config` を使うことを勧めます。

環境変数の前の名前 `LINDERA_CONFIG_PATH` も Lindera 7 では使え、標準エラーに警告が出ます。Lindera 8 で使えなくなります。

## 変更が反映される時点

接続は、表を最初に使うときに設定ファイルから表のトークナイザーを作り、接続を閉じるまで使い続けます。設定ファイル、辞書、ユーザー辞書を変えたら、データベースを開き直します。

索引には、作ったときの設定でのトークンが入っていて、クエリは今の設定で分かち書きされます。トークンが変わる変更の後は、FTS5 のコマンド `rebuild` で各表の索引を作り直します。

```sql
INSERT INTO docs(docs) VALUES('rebuild');
```
