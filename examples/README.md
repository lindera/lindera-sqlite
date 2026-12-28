# Examples

The examples of lindera-sqlite search Japanese text on SQLite with the extension, and with the dependencies that Lindera finds between the words; one of them is a web application that searches the articles of Wikinews. Each has a README in its directory, which says what it shows, how to run it, and how to read its output. The [README of the repository](../README.md) says how to build and load the extension.

| Path | Contents |
| --- | --- |
| [`documents.tsv`](documents.tsv), [`queries.tsv`](queries.tsv) | The 20 documents and the 3 queries that the example in Rust and `compare.py` both search |
| [`ipadic.yml`](ipadic.yml), [`unidic.yml`](unidic.yml) | The configurations of `lindera_tokenizer` for the table of the text, with IPADIC and with UniDic |
| [`cli/`](cli/) | [Search with a downloaded dictionary](cli/README.md): a SQL file that tokenizes text and searches the 11 documents of [`resources/shared/documents.tsv`](../resources/shared/documents.tsv) in the SQLite CLI, with IPADIC downloaded from the release of Lindera |
| [`rust/`](rust/) | [Search with dependency pairs](rust/README.md): the package `lindera-sqlite-examples`, with the example `dependency_pairs`, which compares five ways to query the same index, with IPADIC and [with UniDic](rust/README.md#with-unidic), and the code it shares with the measurement in `eval/` and an end-to-end test |
| [`python/compare.py`](python/compare.py) | [Compare with vector search](python/README.md): full-text search, dependency pairs, vector search and three hybrid ways, side by side |
| [`python/direction/`](python/direction/) | [Check the direction of a relation](python/direction/README.md): whether a way to search tells apart two documents that differ in the direction of a relation alone |
| [`python/requirements.txt`](python/requirements.txt) | The Python packages of `compare.py` and of the scripts of `direction/`, at the versions they were run with |
| [`wasm/`](wasm/) | [Run SQLite and the extension in a browser](https://lindera.github.io/lindera-sqlite/guide/wasm.html#run-the-example): a page that splits text into tokens and searches it, with SQLite WASM and a dictionary that it keeps in the browser |
| [`wikinews/`](wikinews/) | [Search Wikinews in a web application](wikinews/README.md): a web application in Python that indexes the articles of the Japanese Wikinews, and searches them by keywords, with or without the dependency pairs, by vectors, and by the hybrid of the two |
