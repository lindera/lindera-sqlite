# 係り受け解析

Lindera のトークンフィルター `japanese_dependency` は、日本語の文のトークンを文節にまとめ、各トークンに、その文節が係る文節を書き込みます。リリースの拡張はこのフィルターを持ち、モデルをファイルから読みます。

## モデルのダウンロード

Lindera のリリースには、辞書と並んでモデルのアーカイブがあります。

| アーカイブ | 辞書 |
| --- | --- |
| `lindera-dependency-ipadic-7.4.3.zip` | IPADIC |
| `lindera-dependency-unidic-7.4.3.zip` | UniDic |
| `lindera-dependency-unidic-cwj-7.4.3.zip` | 書き言葉用の UniDic |
| `lindera-dependency-unidic-csj-7.4.3.zip` | 話し言葉用の UniDic |

JUMAN の辞書のモデルは公開されていません。IPADIC の例を示します。

```sh
curl -fsSL -O https://github.com/lindera/lindera/releases/download/v7.4.3/lindera-dependency-ipadic-7.4.3.zip
unzip lindera-dependency-ipadic-7.4.3.zip
```

展開すると `lindera-dependency-ipadic/dependency.model` ができます。

## モデルの指定

このフィルターは、設定のトークンフィルターの最初に置きます。

```yaml
segmenter:
  mode: "normal"
  dictionary: "lindera-ipadic"

token_filters:
  - kind: "japanese_dependency"
    args:
      model: "lindera-dependency-ipadic/dependency.model"
  # The other token filters follow.
```

モデルのファイルの相対パスは、辞書のパスと同じく、表を使うプロセスの作業ディレクトリから読みます。

## 索引への影響

何も変わりません。このフィルターはトークンを足しも除きも書き換えもせず、FTS5 が受け取るのは各トークンのテキストと位置だけなので、索引とクエリの結果はフィルターがないときと同じです。索引に入れる時間は長くなり、Lindera の計測では 1 トークンあたり約 5.2 µs 増えます。[フィルターのドキュメント](https://lindera.github.io/lindera/ja/lindera-dependency/token_filter.html)を参照してください。

このフィルターがトークンに書き込んだものは、別のフィルター `japanese_dependency_pair` を通して索引に届きます。このフィルターは、係り受けの関係にある単語のペアをトークンにします。[係り受けのペア](dependency_pairs.md)を参照してください。

## feature

拡張は、既定で有効な feature `dependency` でこのフィルターを持ちます。ほかの feature はモデルを拡張に組み込み、設定は `model: "embedded://ipadic"` のように `embedded://` で指定します。

| feature | モデル |
| --- | --- |
| `dependency`（既定で有効） | パスで指定するモデルのファイル |
| `embed-dependency-ipadic` | 組み込み、IPADIC 用: `embedded://ipadic` |
| `embed-dependency-unidic` | 組み込み、UniDic 用: `embedded://unidic` |
| `embed-dependency-unidic-cwj` | 組み込み、UniDic CWJ 用: `embedded://unidic-cwj` |
| `embed-dependency-unidic-csj` | 組み込み、UniDic CSJ 用: `embedded://unidic-csj` |

既定の feature を無効にした [Rust のアプリケーション](rust.md)のように、これらの feature がどれもないビルドは、このフィルターを指定した設定を読み込めません。feature を付けて拡張をビルドする方法は[ビルド](../development/build.md)にあります。
