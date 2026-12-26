# 辞書の組み込み

リリースの拡張は辞書を組み込んでおらず、辞書をディレクトリから読みます。ソースからビルドした拡張には辞書を組み込めて、ダウンロードが要りません。辞書の feature を付けてビルドし、feature は `FEATURES` で `make build` に渡します（[ビルド](../development/build.md)）。

```sh
make build FEATURES=embed-ipadic
```

| feature | 組み込む辞書 | `resources/` の設定 |
| --- | --- | --- |
| `embed-ipadic` | 日本語（IPADIC） | `lindera.yml` |
| `embed-ipadic-neologd` | 日本語（IPADIC NEologd） | なし |
| `embed-unidic` | 日本語（UniDic） | `lindera-unidic.yml` |
| `embed-jumandic` | 日本語（JUMAN） | `lindera-jumandic.yml` |
| `embed-ko-dic` | 韓国語（ko-dic） | `lindera-ko-dic.yml` |
| `embed-cc-cedict` | 中国語（CC-CEDICT） | `lindera-cc-cedict.yml` |
| `embed-jieba` | 中国語（Jieba） | `lindera-jieba.yml` |
| `embed-cjk` | 日本語（IPADIC）、韓国語（ko-dic）、中国語（Jieba） | 3 つのどれか。設定は辞書を 1 つ指定します |

`make debug` も `FEATURES` を受け取り、複数の feature はカンマで区切ります。IPADIC とその[係り受け](dependency.md#feature)のモデルなら `FEATURES=embed-ipadic,embed-dependency-ipadic` です。

## 組み込んだ辞書の指定

設定では、ディレクトリの代わりに `embedded://` で組み込んだ辞書を指定します。

```yaml
segmenter:
  mode: "normal"
  dictionary: "embedded://ipadic"
```

[`resources/`](https://github.com/lindera/lindera-sqlite/tree/main/resources) の設定は組み込んだ辞書を指定しているので、こうした拡張ではそのまま使えます。feature のない拡張ではファイルを読み込めず、SQLite は `error in tokenizer constructor` を返し、標準エラーには、そのビルドが辞書を組み込んでいないことが出ます（[トラブルシューティング](troubleshooting.md#this-build-does-not-embed-ipadic)）。

## かかるもの

辞書を組み込むと、拡張は辞書の大きさだけ大きくなります。x86_64 の Linux で、IPADIC とその係り受けのモデルを組み込むと 57 MB で、組み込まないと 3.4 MB です。

こうした拡張でも、設定で辞書をディレクトリで指定できるので、1 つのビルドで両方を使えます。
