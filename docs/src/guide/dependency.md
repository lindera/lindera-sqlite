# Dependency Analysis

Lindera has a token filter, `japanese_dependency`, that groups the tokens of a Japanese sentence into bunsetsu, the phrases of Japanese, and writes on each token the bunsetsu it depends on. The extension of a release has it, and reads its model from a file.

## Get a model

The release of Lindera has the models as archives, next to the dictionaries:

| Archive | For the dictionary |
| --- | --- |
| `lindera-dependency-ipadic-7.4.3.zip` | IPADIC |
| `lindera-dependency-unidic-7.4.3.zip` | UniDic |
| `lindera-dependency-unidic-cwj-7.4.3.zip` | UniDic for written Japanese |
| `lindera-dependency-unidic-csj-7.4.3.zip` | UniDic for spoken Japanese |

None is published for the JUMAN dictionary. For IPADIC:

```sh
curl -fsSL -O https://github.com/lindera/lindera/releases/download/v7.4.3/lindera-dependency-ipadic-7.4.3.zip
unzip lindera-dependency-ipadic-7.4.3.zip
```

The archive unpacks into `lindera-dependency-ipadic/dependency.model`.

## Name the model

The filter has to come first among the token filters of the configuration:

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

A relative path to a model file is read from the working directory of the process that uses the table, as that of the dictionary is.

## What it changes in an index

Nothing: the filter adds, removes and rewrites no token, and FTS5 receives only the text and the position of each token, so the index and the results of a query are the same as without the filter. Indexing takes longer: Lindera measured about 5.2 µs more per token. See [the documentation of the filter](https://lindera.github.io/lindera/lindera-dependency/token_filter.html).

What the filter writes on the tokens reaches an index through another filter, `japanese_dependency_pair`, which makes tokens of the pairs of words that depend on each other: see [Dependency Pairs](dependency_pairs.md).

## Features

The extension has the filter with the feature `dependency`, on by default. The other features embed a model in the extension, which a configuration names with `embedded://`, such as `model: "embedded://ipadic"`:

| Feature | Model |
| --- | --- |
| `dependency`, on by default | A model file, named by its path |
| `embed-dependency-ipadic` | Embedded, for IPADIC: `embedded://ipadic` |
| `embed-dependency-unidic` | Embedded, for UniDic: `embedded://unidic` |
| `embed-dependency-unidic-cwj` | Embedded, for UniDic CWJ: `embedded://unidic-cwj` |
| `embed-dependency-unidic-csj` | Embedded, for UniDic CSJ: `embedded://unidic-csj` |

A build with none of these features, as a [Rust application](rust.md) that turns off the default features has it, fails to load a configuration that names the filter. [Build](../development/build.md) shows how to build the extension with features.
