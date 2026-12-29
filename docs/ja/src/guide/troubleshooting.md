# トラブルシューティング

メッセージを探し、その原因を読みます。メッセージは、端末で入力したときの SQLite CLI のものです。ファイルから読ませると、CLI は `Runtime error:` の代わりに `Runtime error near line <n>:` と表示します。メッセージの中のファイル名は例です。

## 拡張を読み込むとき

### Cannot open shared object file

```text
Error: ./liblindera_sqlit.so: cannot open shared object file: No such file or directory
```

パスがファイルを指していません。名前とディレクトリを確かめます。拡張子のないパスには、SQLite が `.so`、`.dylib`、`.dll` を補います。Linux では、ディレクトリのないパスを作業ディレクトリから探さないので、`.load ./liblindera_sqlite lindera_fts5_tokenizer_init` と書きます。[拡張の読み込み](installation.md#拡張の読み込み)を参照してください。

### Undefined symbol

```text
Error: ./liblindera_sqlite.so: undefined symbol: sqlite3_linderasqlite_init
```

`.load` に入口の関数の名前がなく、SQLite がファイル名から作った名前の関数を探しています。名前を渡して、`.load ./liblindera_sqlite lindera_fts5_tokenizer_init` と書きます。

### Unknown command or invalid arguments: "load"

```text
Error: unknown command or invalid arguments:  "load"
```

macOS の `/usr/bin/sqlite3` のように、SQLite CLI が拡張の読み込みを無効にしてビルドされています。Homebrew の SQLite CLI を使います。[SQLite の確認](installation.md#sqlite-の確認)を参照してください。

## 表を作るとき、使うとき

### No such tokenizer: lindera_tokenizer

```text
Runtime error: no such tokenizer: lindera_tokenizer
```

接続が拡張を読み込んでいません。拡張は、データベースのファイルではなく接続に読み込みます。どの接続でも、`lindera_tokenizer` の表を使う最初の文の前に読み込みます。すでにある表を読むときも同じです。

### Error in tokenizer constructor

```text
Runtime error: error in tokenizer constructor
```

表のトークナイザーを作れませんでした。原因は、プロセスの標準エラーの、その前の行に出ています。標準エラーのメッセージごとの原因は次のとおりです。

#### Dictionary field is missing

```text
Failed to create tokenizer: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Parse, source=dictionary field is missing))
```

表に引数 `config` がなく、このプロセスで `LINDERA_CONFIG_FILE` が設定されていません。`config` で表に設定を与えるか、データベースを開くどのプロセスでも環境変数を設定します。[設定ファイルの指定](configuration.md#設定ファイルの指定)を参照してください。

#### Failed to open tokenizer config file

```text
lindera_tokenizer: failed to read the configuration missing.yml: LinderaError(kind=Io, source=Failed to open tokenizer config file: missing.yml)
```

`config` が指定するファイルがありません。相対パスはプロセスの作業ディレクトリから読みます。`LINDERA_CONFIG_FILE` でファイルを指定したときは、行が `Failed to create tokenizer builder:` で始まります。

#### Failed to parse YAML config file

```text
lindera_tokenizer: failed to read the configuration broken.yml: LinderaError(kind=Deserialize, source=Failed to parse YAML config file: broken.yml)
```

ファイルが正しい YAML ではありません。引用符とインデントを確かめます。

#### Dictionary path does not exist

```text
lindera_tokenizer: failed to make a tokenizer from bad_dict.yml: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Io, source=Dictionary path does not exist: lindera-ipadi))
```

設定の行 `dictionary:` が、ディレクトリを指していません。相対パスは、設定ファイルのあるディレクトリからではなく、プロセスの作業ディレクトリから読みます。

#### This build does not embed ipadic

```text
lindera_tokenizer: failed to make a tokenizer from embedded.yml: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Dictionary, source=embedded://ipadic: this build does not embed ipadic, which the feature embed-ipadic embeds, and this build embeds no dictionary; load a built dictionary from its directory instead, such as one of a release))
```

`resources/` の設定のように、設定が組み込みの辞書を指定していて、リリースの拡張のように拡張が辞書を組み込んでいません。`dictionary:` をダウンロードした辞書のディレクトリに変えるか、辞書を組み込んで拡張をビルドします。[辞書の組み込み](embedded_dictionaries.md)を参照してください。

#### Cannot read the dependency model

```text
lindera_tokenizer: failed to make a tokenizer from dep.yml: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Io, source=cannot read the dependency model lindera-dependency-ipadic/dependency.model: No such file or directory (os error 2)))
```

フィルター `japanese_dependency` の `model:` が、ファイルを指していません。モデルをダウンロードします。[係り受け解析](dependency.md#モデルのダウンロード)を参照してください。

#### Failed to open user dictionary CSV file

```text
lindera_tokenizer: failed to make a tokenizer from userdic.yml: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Io, source=Failed to open user dictionary CSV file: "missing.csv"))
```

設定の `user_dictionary:` が、ファイルを指していません。

#### tokenize の引数

```text
lindera_tokenizer: unknown argument "conf": the arguments are config <path> and query any
lindera_tokenizer: unknown value "all" of the argument "query": it is "any"
lindera_tokenizer: the argument "config" has no value
lindera_tokenizer: the argument "config" is given twice
```

オプション `tokenize` の値が誤っています。値は `lindera_tokenizer` の後に、`config` とパス、`query any`、その両方、どちらもなし、のどれかを続けます。[表の作成](fts5.md#表の作成)を参照してください。空白を含むパスは、`tokenize = "lindera_tokenizer config 'my files/lindera.yml'"` のように引用符で囲みます。

### LINDERA_CONFIG_PATH is deprecated

```text
Warning: LINDERA_CONFIG_PATH is deprecated and will be removed in v8.0.0; set LINDERA_CONFIG_FILE instead
```

エラーではなく警告で、表は動きます。環境変数の名前を `LINDERA_CONFIG_FILE` に変えます。

### It is ignored, and will be an error in v8.0.0

```text
Warning: unknown key `token_filter` in the tokenizer configuration, which takes `segmenter`, `character_filters` and `token_filters`; it is ignored, and will be an error in v8.0.0
```

エラーではなく警告で、表は動きますが、警告に出た設定は使われません。この例では、設定に `token_filters:` ではなく `token_filter:` と書いてあるので、その下のフィルターはどれも動きません。`true` を `"true"` と書いたときのように、値の型が違うときも、同じ形の警告が出ます。同じ警告は、1 つのプロセスで 1 回だけ、標準エラー出力に出ます。設定を直すとトークンが変わることがあるので、[索引を作り直します](upgrade.md#索引の作り直し)。警告の出る間違いの一覧は、Lindera のドキュメントの[設定の書き間違い](https://lindera.github.io/lindera/ja/lindera-analysis/configuration.html#設定の書き間違い)にあります。

## クエリが何も見つけないとき

- **単語が長い単語の一部になっている**: IPADIC では「関西国際空港」が 1 つの単語なので、「空港」では見つかりません。`mode: "decompose"` で複合語を分けます。[複合語の分割](configuration.md#複合語の分割)を参照してください。文書のトークンの読み方は[トークンの確認](fts5.md#トークンの確認)にあります
- **文書を索引に入れた後に設定を変えた**: クエリは今の設定で分かち書きされ、索引には当時の設定でのトークンが入っています。索引を作り直します。[索引の作り直し](upgrade.md#索引の作り直し)を参照してください
- **別のプロセスが違う分かち書きをする**: `config` のない表は、プロセスごとの `LINDERA_CONFIG_FILE` のファイルを使います。どのプロセスも同じファイルを読むように、表に `config` を与えます
