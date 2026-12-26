# Embedded Dictionaries

The extension of a release embeds no dictionary, and reads one from its directory. An extension built from the source can have dictionaries inside, which need no download. It is built with the features of the dictionaries, which `FEATURES` gives to `make build` ([Build](../development/build.md)):

```sh
make build FEATURES=embed-ipadic
```

| Feature | Embedded dictionaries | Configuration in `resources/` |
| --- | --- | --- |
| `embed-ipadic` | Japanese (IPADIC) | `lindera.yml` |
| `embed-ipadic-neologd` | Japanese (IPADIC NEologd) | None |
| `embed-unidic` | Japanese (UniDic) | `lindera-unidic.yml` |
| `embed-jumandic` | Japanese (JUMAN) | `lindera-jumandic.yml` |
| `embed-ko-dic` | Korean (ko-dic) | `lindera-ko-dic.yml` |
| `embed-cc-cedict` | Chinese (CC-CEDICT) | `lindera-cc-cedict.yml` |
| `embed-jieba` | Chinese (Jieba) | `lindera-jieba.yml` |
| `embed-cjk` | Japanese (IPADIC), Korean (ko-dic), and Chinese (Jieba) | One of the three, as a configuration names one dictionary |

`make debug` takes `FEATURES` too, and commas separate several features, such as `FEATURES=embed-ipadic,embed-dependency-ipadic` for IPADIC and its model of [dependencies](dependency.md#features).

## Name an embedded dictionary

A configuration names an embedded dictionary with `embedded://`, in place of its directory:

```yaml
segmenter:
  mode: "normal"
  dictionary: "embedded://ipadic"
```

The configurations of [`resources/`](https://github.com/lindera/lindera-sqlite/tree/main/resources) name the embedded dictionaries, so they work as they are with such an extension. An extension without the feature fails to load the file: SQLite says `error in tokenizer constructor`, and the standard error says that the build does not embed the dictionary ([Troubleshooting](troubleshooting.md#this-build-does-not-embed-ipadic)).

## What it costs

A dictionary inside makes the extension larger by the size of the dictionary: with IPADIC and its model of dependencies, it is 57 MB on Linux on x86_64, where it is 3.4 MB without them.

A configuration can still name a dictionary by its directory with such an extension, so one build can use both.
