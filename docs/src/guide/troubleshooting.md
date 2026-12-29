# Troubleshooting

Find the message, and read what causes it. The messages are those of the SQLite CLI typed in a terminal; read from a file, the CLI says `Runtime error near line <n>:` in place of `Runtime error:`. The names of the files in the messages are examples.

## When the extension is loaded

### Cannot open shared object file

```text
Error: ./liblindera_sqlit.so: cannot open shared object file: No such file or directory
```

The path names no file. Check the name and the directory: SQLite adds `.so`, `.dylib` or `.dll` to a path that has no extension. On Linux, a path without a directory is not looked up in the working directory: write `.load ./liblindera_sqlite lindera_fts5_tokenizer_init`. See [Load the extension](installation.md#load-the-extension).

### Undefined symbol

```text
Error: ./liblindera_sqlite.so: undefined symbol: sqlite3_linderasqlite_init
```

`.load` has no name of the entry point, and SQLite looks for one named after the file. Give the name: `.load ./liblindera_sqlite lindera_fts5_tokenizer_init`.

### Unknown command or invalid arguments: "load"

```text
Error: unknown command or invalid arguments:  "load"
```

The SQLite CLI is built without the loading of extensions, as `/usr/bin/sqlite3` of macOS is. Use the SQLite CLI of Homebrew: see [Check SQLite](installation.md#check-sqlite).

## When a table is made or used

### No such tokenizer: lindera_tokenizer

```text
Runtime error: no such tokenizer: lindera_tokenizer
```

The connection has not loaded the extension. An extension is loaded into a connection, not into a database file: load it in every connection, before the first statement that uses a table of `lindera_tokenizer`, also to read a table that is already there.

### Error in tokenizer constructor

```text
Runtime error: error in tokenizer constructor
```

The tokenizer of the table could not be made, and the cause is on the standard error of the process, on the line before. The causes, by the message on the standard error:

#### Dictionary field is missing

```text
Failed to create tokenizer: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Parse, source=dictionary field is missing))
```

The table has no argument `config`, and `LINDERA_CONFIG_FILE` is not set in this process. Give the table a configuration with `config`, or set the variable in every process that opens the database: see [Name the configuration file](configuration.md#name-the-configuration-file).

#### Failed to open tokenizer config file

```text
lindera_tokenizer: failed to read the configuration missing.yml: LinderaError(kind=Io, source=Failed to open tokenizer config file: missing.yml)
```

The file that `config` names is not there. A relative path is read from the working directory of the process. When `LINDERA_CONFIG_FILE` names the file, the line begins with `Failed to create tokenizer builder:`.

#### Failed to parse YAML config file

```text
lindera_tokenizer: failed to read the configuration broken.yml: LinderaError(kind=Deserialize, source=Failed to parse YAML config file: broken.yml)
```

The file is not valid YAML. Check the quotes and the indentation.

#### Dictionary path does not exist

```text
lindera_tokenizer: failed to make a tokenizer from bad_dict.yml: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Io, source=Dictionary path does not exist: lindera-ipadi))
```

The line `dictionary:` of the configuration names no directory. A relative path is read from the working directory of the process, not from the directory of the configuration file.

#### This build does not embed ipadic

```text
lindera_tokenizer: failed to make a tokenizer from embedded.yml: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Dictionary, source=embedded://ipadic: this build does not embed ipadic, which the feature embed-ipadic embeds, and this build embeds no dictionary; load a built dictionary from its directory instead, such as one of a release))
```

The configuration names an embedded dictionary, such as those of `resources/` do, and the extension has none, as that of a release. Change `dictionary:` to the directory of a downloaded dictionary, or build the extension with the dictionary inside: see [Embedded Dictionaries](embedded_dictionaries.md).

#### Cannot read the dependency model

```text
lindera_tokenizer: failed to make a tokenizer from dep.yml: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Io, source=cannot read the dependency model lindera-dependency-ipadic/dependency.model: No such file or directory (os error 2)))
```

The `model:` of the filter `japanese_dependency` names no file. Download the model: see [Dependency Analysis](dependency.md#get-a-model).

#### Failed to open user dictionary CSV file

```text
lindera_tokenizer: failed to make a tokenizer from userdic.yml: LinderaError(kind=Parse, source=failed to build tokenizer: LinderaError(kind=Io, source=Failed to open user dictionary CSV file: "missing.csv"))
```

The `user_dictionary:` of the configuration names no file.

#### The arguments of tokenize

```text
lindera_tokenizer: unknown argument "conf": the arguments are config <path> and query any
lindera_tokenizer: unknown value "all" of the argument "query": it is "any"
lindera_tokenizer: the argument "config" has no value
lindera_tokenizer: the argument "config" is given twice
```

The value of the option `tokenize` is wrong. It is `lindera_tokenizer`, then `config` and a path, `query any`, both, or neither: see [Make a table](fts5.md#make-a-table). A path with spaces has to be quoted, as in `tokenize = "lindera_tokenizer config 'my files/lindera.yml'"`.

### LINDERA_CONFIG_PATH is deprecated

```text
Warning: LINDERA_CONFIG_PATH is deprecated and will be removed in v8.0.0; set LINDERA_CONFIG_FILE instead
```

A warning, not an error: the table works. Rename the variable to `LINDERA_CONFIG_FILE`.

### It is ignored, and will be an error in v8.0.0

```text
Warning: unknown key `token_filter` in the tokenizer configuration, which takes `segmenter`, `character_filters` and `token_filters`; it is ignored, and will be an error in v8.0.0
```

A warning, not an error: the table works, but without the setting that the warning names. Here the configuration has `token_filter:` in place of `token_filters:`, so none of the filters under it runs. A value of the wrong type, such as `"true"` in place of `true`, has a warning of the same kind. Each warning is written once in a process, on its standard error. Correct the configuration, and [rebuild the index](upgrade.md#rebuild-an-index), as the setting can change the tokens. The documentation of Lindera lists the [mistakes in a configuration](https://lindera.github.io/lindera/lindera-analysis/configuration.html#mistakes-in-a-configuration).

## When a query finds nothing

- **The word is part of a longer word**: 空港 does not find 関西国際空港, which IPADIC has as one word. Split the compound words with `mode: "decompose"`: see [Split compound words](configuration.md#split-compound-words). [See the tokens](fts5.md#see-the-tokens) shows how to read the tokens of a document
- **The configuration changed after the documents were indexed**: a query is tokenized with the configuration of now, and the index has the tokens of the configuration then. Rebuild the index: see [Rebuild an index](upgrade.md#rebuild-an-index)
- **Another process tokenizes otherwise**: a table without `config` takes the file of `LINDERA_CONFIG_FILE` of each process. Give the table `config`, so that every process reads the same file
