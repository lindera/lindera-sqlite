# Search Wikinews in a web application

[`examples/wikinews/`](./) is a small web application in Python: it puts the articles of the Japanese [Wikinews](https://ja.wikinews.org/) into one SQLite database, and searches them from a page in a browser, by keywords, by vectors, and by the hybrid of the two. Where the other examples print tables for 20 handmade documents, this one is something to use, on some thousands of real articles, and its code is commented for a reader who is new to full-text search and to vector search. With a switch on the page, the search by keywords also counts the dependency pairs of the query, which the extension indexes. Unlike the other examples, it reads the dictionary and the model of the dependency filter from files, which it downloads, and not from inside the extension. CI does not run it.

![The page with the first three results of the hybrid for 首相が辞任を表明した: each shows its places in the rankings of the keywords and of the vectors, and the dependency pairs it has](search.png)

The page after a search by the hybrid, with the dump of 20261213. The articles in the picture are from [Wikinews](https://ja.wikinews.org/), under the [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/) license.

| File | Contents |
| --- | --- |
| [`index.py`](index.py) | Downloads the dump of Wikinews, the dictionary and the model of the dependency filter, and makes the database: the articles, the FTS5 indexes of the words and of the dependency pairs, and the embeddings |
| [`server.py`](server.py) | The HTTP server, made with `http.server` of the standard library: the page, and a JSON API |
| [`search.py`](search.py) | What the two share: the tables, and the three ways to search. Start reading here |
| [`static/index.html`](static/index.html) | The page, in plain JavaScript |
| [`test_wikinews.py`](test_wikinews.py) | The tests, which need no embedding model |
| [`requirements.txt`](requirements.txt) | The Python packages, at the versions the example was run with |

## How it searches

The database has `articles` with the rows, and indexes on them: `articles_fts`, an FTS5 table with `lindera_tokenizer` and the filters of [`ipadic.yml`](../ipadic.yml); `articles_pairs` and `articles_particles`, two FTS5 tables with the filters of the configurations of [Index dependency pairs](../../README.md#index-dependency-pairs), whose tokens are the dependency pairs of a text, `首相>表明` in the first and `首相/が>表明`, with the particle, in the second; and `articles_vec`, a `vec0` table of [sqlite-vec](https://github.com/asg017/sqlite-vec) with one embedding of [cl-nagoya/ruri-v3-30m](https://huggingface.co/cl-nagoya/ruri-v3-30m), 256 numbers, for each article, made of its title and its text.

| Way | Ranking |
| --- | --- |
| Keywords | An OR of the words of the query in `articles_fts`, by `-bm25()`. The words are those of the index: the query goes through the same tokenizer inside SQLite, in a temporary FTS5 table whose vocabulary `fts5vocab` reads, so 地震が起きました looks for 地震 and 起きる |
| Vectors | The cosine distance between the embedding of the query and those of the articles, by the KNN of `vec0` |
| Hybrid | Reciprocal rank fusion of the first 100 of each of the two: the sum of 1 / (60 + place) |

The keywords find an article by the words it has, and the vectors by what it means. The page shows, under each result, its place in each of the two rankings, so that one sees which of them found it.

The switch 係り受け of the page, next to the ways to search, turns the dependencies on and off, and is on at first. With it on, the keywords add to the `-bm25()` of an article 1 for each pair of the query that it has, and 0.05 for each pair with the particle, the constants of [Measuring the weights](../../README.md#measuring-the-weights). The pairs reorder the articles that the words find, and find none themselves; the hybrid fuses the ranking that they give with the vectors. The vectors alone do not use them, and the switch is disabled in that way.

The pairs of a query are made as its words are, through a temporary FTS5 table with the tokenizer of the index. The articles with a pair are then read from an `fts5vocab` table of the index, by equality on the token, and not with `MATCH`: FTS5 runs the string of a `MATCH` through the tokenizer, which would parse `首相>表明` as a sentence. The page shows the pairs of the query, and under each result those that the article has.

## Run it

The Python has to load extensions into its `sqlite3`, as [Compare with vector search](../python/README.md) says. On Linux, from the root of the repository:

```shell
python3 -m venv .venv
.venv/bin/pip install torch==2.15.0 --index-url https://download.pytorch.org/whl/cpu
.venv/bin/pip install -r examples/wikinews/requirements.txt
cargo build --release --features=dependency
.venv/bin/python examples/wikinews/index.py --extension target/release/liblindera_sqlite.so
.venv/bin/python examples/wikinews/server.py --extension target/release/liblindera_sqlite.so
```

Then open <http://127.0.0.1:8000/>. The server listens on the loopback address alone unless `--host` says otherwise; it has no authentication, and answers one search at a time.

The extension is built with the dependency filter alone, `--features=dependency`, and has no dictionary inside: it is 3.7 MB, where the build with `embed-ipadic` and `embed-dependency-ipadic` is 58 MB. `index.py` downloads the dictionary, IPADIC, and the model of the dependency filter for it, from the [release of Lindera](https://github.com/lindera/lindera/releases) of the version of the build, which it reads in `Cargo.lock`: `lindera-ipadic-7.4.2.zip`, 10.5 MB, and `lindera-dependency-ipadic-7.4.2.zip`, 2.9 MB, which unpack to 52 MB in `examples/wikinews/data/lindera-7.4.2/`. A dictionary and the code that reads it have to be of the same version; `--lindera-version` names another. It then writes the configurations of the three FTS5 tables into `examples/wikinews/data/config/`: those of the repository, with the paths of the two in place of `embedded://ipadic`:

```yaml
segmenter:
  mode: "normal"
  dictionary: "/path/to/examples/wikinews/data/lindera-7.4.2/lindera-ipadic"
  keep_whitespace: false

token_filters:
  - kind: "japanese_dependency"
    args:
      model: "/path/to/examples/wikinews/data/lindera-7.4.2/lindera-dependency-ipadic/dependency.model"
  - kind: "japanese_dependency_pair"
    args:
      form: "word"
```

`--dictionary` and `--dependency-model` give a dictionary and a model at hand instead of the download. With `embedded://ipadic` for both, the example runs on an extension built with `--features=embed-ipadic,embed-dependency-ipadic`, as the other examples do. The database, the pairs and the scores of the searches below are the same either way.

`index.py` also downloads the latest dump of the search index of the Japanese Wikinews from <https://dumps.wikimedia.org/other/cirrus_search_index/>, which has the text of each page without its markup, into `examples/wikinews/data/`, and the embedding model, about 150 MB, from the Hugging Face Hub. With the dump of 20261129, a file of 6.4 MB with 4,613 pages, it indexed the 4,111 that have a text, the others being redirects, in 247 and 241 seconds in two runs on a Ryzen AI Max+ 395, without a GPU, and made a database of 47 MB, with 292,770 different pairs without the particle; with the embedded dictionary, the same took 249 seconds. Before the example had the indexes of the pairs, it took 167 and 186 seconds in two runs, and the database was 34 MB. The model reads up to 2,048 tokens of an article, which cuts 13 of those articles. `--limit 200` indexes the first 200 articles alone, to try the example quickly. `--force` makes the database again when it is there. The database names the configurations of its three FTS5 tables by their paths, and they name the dictionary and the model by theirs, so make it again when the repository moves.

The tests take the extension, built with the same feature, from `target/release` or `target/debug`, or from the path in `LINDERA_SQLITE_EXTENSION`. They download nothing: they read the dictionary and the model that `index.py` downloaded, so run it first, with `--limit 20` for a short run. Without them, the tests of the database and of the server are skipped, unless the extension has the two inside:

```shell
.venv/bin/python -m unittest discover -s examples/wikinews -v
```

## What the three ways find

With that database, a search took 3 to 23 milliseconds by keywords, 9 to 14 by vectors, and 13 to 30 by the hybrid, for the queries of this page and 1 to 20 results; the dependencies added 4 milliseconds or less. One search among some dozens took 248.

The query お金の価値が下がって物の値段が上がる describes inflation in words that an article on it need not have. Its words in the index are お金, 上がる, 下がる, 価値, 値段 and 物. The first three results of each way:

| Place | Keywords | Vectors | Hybrid |
| --- | --- | --- | --- |
| 1 | 「イラク・ディナールの価値が上がる」と虚偽で勧誘、詐欺未遂で男3人を逮捕 | インドネシア・ルピア急落、1ドル10397.4ルピアに | 都内23区の中古マンションの平均価格が史上初の1.2億円超え (keywords 2, vectors 15) |
| 2 | 都内23区の中古マンションの平均価格が史上初の1.2億円超え | インドネシアで石油製品が平均2倍以上の値上げ | 「イラク・ディナールの価値が上がる」と虚偽で勧誘、詐欺未遂で男3人を逮捕 (keywords 1, vectors 20) |
| 3 | 2008M-1グランプリ、NON STYLE優勝 | ジンバブエでまた超デノミ実施 | ウナギ減少、価格上昇 (keywords 18, vectors 6) |

The keywords find articles that have 価値 or 上がる, whatever they are about; the vectors find a currency that falls and prices that rise. The hybrid puts first what both rankings have, so here, where the words of the query lead the keywords astray, it is not better than the vectors alone: the fall of the rupiah is its fourth, at the places 66 and 1. For a query made of the words of the articles, such as 地震 津波, both rankings find articles on earthquakes and tsunamis, and the first of the hybrid, ロシア・カムチャツカ半島沖でM8.8の地震, is the third of the keywords and the fourth of the vectors. Neither of the two queries changes with the switch of the dependencies: 地震 津波 has no pair, and no article among the first has a pair of the other.

## What the dependencies change

The query 首相が辞任を表明した has the words する, 表明, 辞任 and 首相, and the pairs `辞任>表明`, `首相>表明`, `辞任/を>表明` and `首相/が>表明`. The first five results of the keywords, with the switch off and on:

| Place | Off | `-bm25()` | On | `-bm25()` + pairs | Pairs of the article |
| --- | --- | --- | --- | --- | --- |
| 1 | イラクのマリキ首相が辞任を表明 | 16.82 | イラクのマリキ首相が辞任を表明 | 16.82 + 2.10 | `辞任>表明` `首相>表明` `辞任/を>表明` `首相/が>表明` |
| 2 | 安倍首相、辞任の意向を表明 - 所信表明直後 | 16.75 | 福田首相、辞意を表明 - 在任1年、改造後1ヶ月で | 16.68 + 2.05 | `辞任>表明` `首相>表明` `辞任/を>表明` |
| 3 | 福田首相、辞意を表明 - 在任1年、改造後1ヶ月で | 16.68 | 石破首相が辞任を正式表明 | 16.39 + 2.10 | `辞任>表明` `首相>表明` `辞任/を>表明` `首相/が>表明` |
| 4 | 石破首相が辞任を正式表明 | 16.39 | 安倍首相、辞任の意向を表明 - 所信表明直後 | 16.75 + 1.00 | `首相>表明` |
| 5 | ドイツ「大連立」、2党首が入閣を辞退 | 14.61 | ドイツ「大連立」、2党首が入閣を辞退 | 14.61 + 1.05 | `辞任>表明` `辞任/を>表明` |

The same five articles come first either way, as the words find them; the pairs reorder them. The three where a prime minister states a resignation in the words of the query go above the fourth, which the words alone put second. That fourth shows a limit of the pairs: it is as much on the subject, but it writes 辞任の意向を表明, where 辞任 depends on 意向 and not on 表明, so it has one pair of the query and not two. In the hybrid, the same four articles are the first four with the switch off and on, in the same order: the vectors, which do not change, count as much as the keywords there. How much the pairs help a ranking is measured, on quiz questions, in [Measuring the weights](../../README.md#measuring-the-weights); this example shows what they do, on one query.

The API gives the same as JSON. `GET /api/search?q=首相が辞任を表明した&mode=hybrid&limit=1`, with the query percent-encoded, answers, with the categories and the snippet shortened here:

```json
{
    "query": "首相が辞任を表明した",
    "mode": "hybrid",
    "dependency": true,
    "terms": ["する", "表明", "辞任", "首相"],
    "pairs": ["辞任>表明", "首相>表明", "辞任/を>表明", "首相/が>表明"],
    "results": [
        {
            "id": 25637,
            "title": "イラクのマリキ首相が辞任を表明",
            "url": "https://ja.wikinews.org/?curid=25637",
            "created": "2014-08-16T01:37:25Z",
            "categories": ["2014年8月16日", "イラク", "政治"],
            "snippet": [["【2014年8月16日】 イラクのマリキ", false], ["首相", true], ["がイラク現地時間の14日(UTC+3)に、現職の", false]],
            "score": 0.03278688524590164,
            "keyword": {
                "place": 1,
                "score": 18.922075467228368,
                "words": 16.822075467228366,
                "pairs": ["辞任>表明", "首相>表明", "辞任/を>表明", "首相/が>表明"]
            },
            "vector": {"place": 1, "distance": 0.1128859892487526}
        }
    ],
    "milliseconds": 16.8
}
```

`mode` is `keyword`, `vector` or `hybrid`, `dependency` is `on`, which it is without the parameter, or `off`, and `limit` is 1 to 50. `pairs` has the pairs of the query, and `keyword` of a result its score, the part of it that the words give, and the pairs that the article has. `snippet` is a list of pieces of text, each with whether it is a word that matches, which the page marks. `GET /api/info` tells the number of the articles, the dump and the embedding model of the database.

## The articles

The text of Wikinews is under the [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/) license, as the site states. The repository has none of it but the excerpts in the picture above: `index.py` downloads the dump, and `.gitignore` leaves `examples/wikinews/data/` out. The page names Wikinews and the license, and links each result to its article.
