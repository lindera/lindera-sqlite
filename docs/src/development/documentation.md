# Documentation

This documentation is made with [mdBook](https://rust-lang.github.io/mdBook/). It is two books, with the same pages:

| Language | Source | Published at |
| --- | --- | --- |
| English | `docs/src` | <https://lindera.github.io/lindera-sqlite/> |
| Japanese | `docs/ja/src` | <https://lindera.github.io/lindera-sqlite/ja/> |

## See a change

Install mdBook 0.5.4, the version that the CI uses, from its [releases](https://github.com/rust-lang/mdBook/releases/tag/v0.5.4) or with Cargo:

```sh
cargo install mdbook --version 0.5.4 --locked
```

Then open a book in a browser. The page follows the changes of the files:

```sh
mdbook serve docs --open
mdbook serve docs/ja --open
```

## Rules

- Change both languages in the same pull request. The files have the same names, and the headings the same order
- A new page needs a line in both files `SUMMARY.md`
- An explanation has one place. `README.md` and the READMEs of the examples link to a page here, and do not repeat it. For what Lindera does, link to the [documentation of Lindera](https://lindera.github.io/lindera/)
- Run the commands and the queries, and paste their output. Take the output that the SQLite CLI shows in a terminal, and the messages of errors as it prints them
- mdBook does not check the links to other pages and to headings: follow them in the browser

## The blocks that a test reads

[Index the pairs](../guide/dependency_pairs.md#index-the-pairs) has three code blocks between markers, `<!-- the statements of dependency_pair_indexes -->`, `<!-- the query of dependency_pair_indexes -->`, and `<!-- the output of dependency_pair_indexes -->`, each up to its `<!-- end of ... -->`. The test `dependency_pair_indexes` of `make test-features` runs the statements and the query, and compares the output with the block. The Japanese page has the same markers and the same blocks, which the test checks: change both, and keep the markers ([Testing](testing.md#the-outputs-in-the-documentation)).

## Publication

The workflow `deploy-docs.yml` builds both books on a pull request that changes `docs/`, and publishes nothing. When the pull request is merged, it builds them again from `main` and publishes them on GitHub Pages.

The publication needs "GitHub Actions" as the source in the settings of the repository, under "Pages".

The search of mdBook finds no Japanese words, so the Japanese book has it turned off.
