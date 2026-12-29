# Upgrade

The version of lindera-sqlite is that of the Lindera it is made with. A new version of Lindera can change the tokens of a text, and an index holds the tokens of the version that made it.

## Rebuild an index

A query is tokenized with the extension that is loaded now, and the documents were indexed with the one that was loaded then. When the two give different tokens for the same text, a query can miss the documents that it should find. After a move to a release of another version of Lindera, or to another version of the dictionary, or after a change of the filters, rebuild each table once, with the `rebuild` command of FTS5:

```sql
INSERT INTO docs(docs) VALUES('rebuild');
```

`rebuild` reads the text again, from the table itself or from its external content, and tokenizes it with the tokenizer of now. A contentless table, made with `content = ''`, has no text to read: make it again, and insert the documents again.

Release 7.2.0 changed which tokens two configurations remove: `resources/lindera.yml`, for IPADIC, removes opening brackets and conjunctive particles, such as て, で, が, ので and けれど, and `resources/lindera-unidic.yml` removes particles, punctuation and brackets, which it kept before. A phrase query no longer matches text indexed with the earlier configuration: rebuild such a table.

Release 7.5.0 changed the tokens of numbers of `resources/lindera.yml`: a number in kanji becomes Arabic numerals, and its counter a token of its own, so that 三十五本 and 35本 both give 35 and 本 ([Convert numbers](configuration.md#convert-numbers)). A query with a number misses the text indexed with the earlier configuration: rebuild such a table.

The same release lowers the case of the letters with `resources/lindera.yml`, and removes the symbols that the earlier configuration kept, such as `,` and `?` ([Ignore case and symbols](configuration.md#ignore-case-and-symbols)). In text indexed with the earlier configuration, a query no longer finds a word with an uppercase letter, nor a phrase over a symbol: rebuild such a table. One rebuild does for both changes.

The dictionary `lindera-sudachidict` of 7.5.0 is made from a later release of SudachiDict, which adds and removes words: rebuild a table after a move to it. The other dictionaries of 7.5.0 have the same words as those of 7.4.3.

Release 7.5.0 also corrected the marks of `highlight()` and `snippet()` in a text that the character filters make shorter. With `resources/lindera.yml` and the query 123, the marks in リンデラを使う１２３ were inside the character う, and are now around １２３. This needs no rebuild: FTS5 tokenizes the text again to place the marks.

## Move from an archive with a dictionary

The archives of the releases up to 7.4.2 have the dictionary inside the extension, and a `lindera.yml` that names it with `embedded://`. The extension of a later release embeds no dictionary. To move from one of those archives:

1. Download the dictionary that the archive had, of the version of the new release ([Get a dictionary](configuration.md#get-a-dictionary)). `lindera-sqlite-ipadic` had IPADIC, and the others the dictionary of their name; `lindera-sqlite`, with no dictionary in its name, had IPADIC, ko-dic and Jieba, and its `lindera.yml` names IPADIC.
2. Change the line `dictionary:` of the `lindera.yml` of the archive from `embedded://ipadic`, or that of its dictionary, to the directory of the downloaded one. Keep its filters.
3. Replace the shared library.

An index stays valid when the version of the dictionary and the filters are the same as those it was made with. When the new release is of another version of Lindera, the tokens can differ: [rebuild the index](#rebuild-an-index).

Or build the extension with the dictionary inside ([Embedded Dictionaries](embedded_dictionaries.md)), and keep the `lindera.yml` as it is.
