"""What index.py and server.py share: the database of the articles of Wikinews, and the three ways
to search it.

The database is one SQLite file with:

- `articles`: the articles, with the id of the page on Wikinews as the key;
- `articles_fts`: an FTS5 table of the titles and the texts, with lindera_tokenizer and the
  configuration examples/ipadic.yml, which indexes the base forms of the content words;
- `articles_vec`: a vec0 table of sqlite-vec with one embedding for each article;
- `meta`: the dump and the embedding model that the database was made with.

The ways to search are:

- the keywords: an OR of the words of the query, ranked by bm25();
- the vectors: the articles nearest to the embedding of the query, by the cosine distance;
- the hybrid: reciprocal rank fusion (RRF) of the two rankings.

Why two ways, and a hybrid of them:

- A search by keywords finds the articles that have the words of the query. It is exact, and
  good for names and rare words, but it misses an article that says the same thing in other
  words.
- A search by vectors turns the query and each article into a list of numbers, an embedding,
  with a language model that puts texts of a similar meaning near each other. It finds an
  article in other words, but can miss the one that has the very name that was asked for.
- The hybrid takes the best of each ranking, so that an article that either way finds comes up,
  and one that both find comes first.

Japanese is written without spaces between the words, so the full-text search of SQLite (FTS5)
cannot split it by itself. The extension of lindera-sqlite gives FTS5 a tokenizer that splits
Japanese text into words with a dictionary: that is what makes the search by keywords work here.
"""

import json
import sqlite3
from pathlib import Path

import sqlite_vec

# The configuration of lindera_tokenizer for the table of the titles and the texts: that of the
# other examples, with the IPADIC dictionary embedded in the extension. It keeps the nouns, the
# verbs and the adjectives, and turns each into its base form: 起きた and 起きます are both
# indexed as 起きる, so a query with one form finds a text with another, and particles such as
# が and を, which every text has, are left out of the index.
CONFIG = Path(__file__).resolve().parent.parent / "ipadic.yml"

# The embedding model of the example, its revision on the Hugging Face Hub, and the prefixes that
# its card gives for a query and for a document. The revision is fixed, so that the example
# makes the same embeddings whenever it is run. The model was trained with these prefixes, to
# tell a short query from a long document; leaving them out makes its results worse.
MODEL = "cl-nagoya/ruri-v3-30m"
REVISION = "24899e5de370b56d179604a007c0d727bf144504"
QUERY_PREFIX = "検索クエリ: "
DOCUMENT_PREFIX = "検索文書: "

# The constant of RRF, and the number of articles that the hybrid takes from each ranking.
# 60 is the constant of the paper that proposed RRF (Cormack, Clarke and Büttcher, 2009), and
# what most implementations use. The hybrid looks deeper than the results it shows, because an
# article at the 30th place of both rankings can deserve a place among the first ten.
RRF_K = 60
CANDIDATES = 100

# The ways to search.
MODES = ("keyword", "vector", "hybrid")

# The marks that snippet() puts around a word that matches: two control characters, which a
# page never shows. No text has them, as `read_dump` drops the control characters, so a mark in
# a snippet is always one that snippet() put there. HTML tags such as <mark> would not do: the
# text of an article could have the same characters, and the page would have to trust them.
MARK_START, MARK_END = "\x02", "\x03"

# The number of tokens of a snippet, and of characters of the opening of a text that stands in for
# one when the keywords do not find the article.
SNIPPET_TOKENS = 40
OPENING_CHARACTERS = 120


def connect(database, extension, readonly=False):
    """A connection to `database` with the extension of lindera-sqlite and sqlite-vec loaded.

    The connection can be used from another thread than the one that made it, one thread at a
    time: the server keeps one and uses it under a lock.
    """
    if readonly:
        # A database is opened read-only through a URI, file:///path?mode=ro. A statement that
        # would write it then fails.
        connection = sqlite3.connect(
            f"{Path(database).resolve().as_uri()}?mode=ro", uri=True, check_same_thread=False
        )
    else:
        connection = sqlite3.connect(database, check_same_thread=False)
    # An extension is a shared library (.so, .dylib or .dll) that adds features to SQLite: here,
    # the tokenizer `lindera_tokenizer` for FTS5, and the tables `vec0` of sqlite-vec. Loading
    # one runs its code, so SQLite refuses to until it is allowed, and the example forbids it
    # again as soon as the two are loaded. An extension is loaded into a connection, not into a
    # database file: every connection that uses the tables has to load them.
    connection.enable_load_extension(True)
    connection.load_extension(str(Path(extension).resolve()), entrypoint="lindera_fts5_tokenizer_init")
    sqlite_vec.load(connection)
    connection.enable_load_extension(False)
    return connection


def tokenize_option(config):
    """The option `tokenize` of an FTS5 table for lindera_tokenizer with the file `config`.

    The option names the tokenizer, then its arguments: `lindera_tokenizer config '<file>'` tells
    the extension to read its settings from the file. The whole is quoted once more for SQL.
    """
    path = str(Path(config).resolve())
    # The path goes into the text of a statement, where a quote would end the string early.
    # Values of a statement are passed apart from its text, with `?`, wherever SQLite lets
    # them be; the options of a virtual table are one of the few places where it does not.
    if "'" in path or '"' in path:
        raise ValueError(f"a quote in the path of the configuration: {path}")
    return f"\"lindera_tokenizer config '{path}'\""


def create_schema(connection, dimension, config=CONFIG):
    """Makes the tables of an empty database, for embeddings of `dimension` numbers."""
    connection.executescript(
        f"""
        -- The articles themselves. The two tables below are indexes on them, and have the
        -- same id for the same article.
        CREATE TABLE articles (
            id INTEGER PRIMARY KEY,
            title TEXT NOT NULL,
            text TEXT NOT NULL,
            categories TEXT NOT NULL,
            created TEXT NOT NULL
        );

        -- The full-text index. FTS5 keeps, for each word, the list of the articles that have
        -- it (an inverted index), so that a search reads the lists of the words of the query
        -- instead of every article. `content` makes it an external-content table: it stores
        -- the index alone, and reads the title and the text from `articles` when it needs
        -- them, so the texts are not kept twice. `tokenize` is how it splits a text into words.
        CREATE VIRTUAL TABLE articles_fts USING fts5(title, text,
            content = 'articles', content_rowid = 'id', tokenize = {tokenize_option(config)});

        -- The embeddings: for each article, a vector of `dimension` floating-point numbers.
        -- With the cosine distance, two vectors that point the same way are at the distance 0,
        -- and the distance grows as the angle between them does; their lengths do not count.
        CREATE VIRTUAL TABLE articles_vec USING vec0(
            embedding float[{int(dimension)}] distance_metric=cosine);

        -- What the database was made with, as pairs of a key and a value.
        CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        """
    )
    connection.execute(
        "INSERT INTO meta (key, value) VALUES ('config', ?)", (str(Path(config).resolve()),)
    )


def insert_articles(connection, articles, embeddings):
    """Puts `articles`, as `read_dump` gives them, and their `embeddings` into the three tables."""
    # strict=True raises an error when the two lists differ in length, instead of dropping the
    # rest of the longer one without a word.
    for article, embedding in zip(articles, embeddings, strict=True):
        # The values go in through the `?` placeholders, never by building the statement out of
        # strings: SQLite then takes them as values whatever characters they have, which keeps
        # a quote in a title from breaking the statement (SQL injection).
        connection.execute(
            "INSERT INTO articles (id, title, text, categories, created) VALUES (?, ?, ?, ?, ?)",
            (
                article["id"],
                article["title"],
                article["text"],
                # A list in one column, as JSON. ensure_ascii=False keeps the Japanese readable.
                json.dumps(article["categories"], ensure_ascii=False),
                article["created"],
            ),
        )
        # An external-content table does not follow `articles` by itself: the same title and
        # text are given to it, with the same id, and it indexes their words.
        connection.execute(
            "INSERT INTO articles_fts (rowid, title, text) VALUES (?, ?, ?)",
            (article["id"], article["title"], article["text"]),
        )
        # sqlite-vec takes a vector as the bytes of its 32-bit floats, which
        # serialize_float32 makes of a list of numbers.
        connection.execute(
            "INSERT INTO articles_vec (rowid, embedding) VALUES (?, ?)",
            (article["id"], sqlite_vec.serialize_float32(list(embedding))),
        )


def set_meta(connection, values):
    """Writes the pairs of `values` into `meta`."""
    connection.executemany(
        "INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)",
        [(key, str(value)) for key, value in values.items()],
    )


def get_meta(connection):
    """The pairs of `meta`."""
    return dict(connection.execute("SELECT key, value FROM meta"))


def clean(text):
    """`text` without control characters, each one made a space, so that none is taken for a mark
    of a snippet."""
    # The control characters are those below U+0020, among them the tab and the line feed, and
    # U+007F.
    return "".join(" " if ord(character) < 0x20 or ord(character) == 0x7F else character for character in text)


def read_dump(lines):
    """The articles of a dump of the search index of Wikinews, from its lines.

    The dump has the format of the bulk API of Elasticsearch: a line with an action, then a line
    with the document of a page, each a JSON object:

        {"index": {"_id": 28809}}
        {"page_id": 28809, "namespace": 0, "title": "...", "text": "...", "category": [...], ...}

    A page without text, which a redirect is, and a page outside the namespace of the articles
    give nothing.

    The function is a generator: `yield` hands out one article at a time, so a caller can read
    a large dump without keeping all of it in memory.
    """
    for line in lines:
        line = line.strip()
        if not line:
            continue
        page = json.loads(line)
        # A line with an action has `index` and nothing of a page.
        if "index" in page and "title" not in page:
            continue
        text = clean(page.get("text") or "").strip()
        # The namespace 0 has the articles; the others have the pages of users, of help, and
        # so on.
        if not text or page.get("namespace", 0) != 0:
            continue
        yield {
            "id": int(page["page_id"]),
            "title": clean(page.get("title") or ""),
            "text": text,
            "categories": [clean(category) for category in page.get("category") or []],
            "created": page.get("create_timestamp") or "",
        }


class SentenceEmbedder:
    """An embedding model of sentence-transformers, with the prefixes of a query and a document.

    The model reads a text and gives a vector, 256 numbers for the model of the example, such
    that texts of a similar meaning get vectors that are near each other. The articles are
    embedded once, by index.py; a search embeds the query, and looks for the nearest articles.
    The query has to be embedded with the same model as the articles: the numbers of two models
    mean different things.
    """

    def __init__(self, model, revision, query_prefix, document_prefix, max_tokens):
        # Imported here, and not at the top of the file, so that the tests, which put a fake in
        # the place of this class, need no PyTorch.
        from sentence_transformers import SentenceTransformer

        # The first use downloads the model from the Hugging Face Hub, and keeps it in
        # ~/.cache/huggingface for the next ones.
        self.model = SentenceTransformer(model, revision=revision, device="cpu")
        # A model reads a text as tokens, pieces of words, up to a limit; what is beyond it
        # is cut. A lower limit is faster, and embeds less of a long article.
        self.model.max_seq_length = max_tokens
        self.query_prefix = query_prefix
        self.document_prefix = document_prefix
        self.dimension = self.model.get_embedding_dimension()

    def documents(self, texts, batch_size=16):
        """The embeddings of `texts` as documents, each a list of numbers."""
        # normalize_embeddings=True makes each vector of the length 1. The cosine distance does
        # not need it, but vectors of one length are what most tools expect.
        return self.model.encode(
            [self.document_prefix + text for text in texts],
            normalize_embeddings=True,
            batch_size=batch_size,
        ).tolist()

    def query(self, text):
        """The embedding of `text` as a query."""
        return self.model.encode([self.query_prefix + text], normalize_embeddings=True)[0].tolist()


def embedder_of(connection):
    """The embedding model that the database of `connection` was made with.

    index.py writes the model and its settings into `meta`, so that the server embeds a query
    as the articles were, without being told again.
    """
    meta = get_meta(connection)
    return SentenceEmbedder(
        meta["model"],
        meta["revision"] or None,
        meta["query_prefix"],
        meta["document_prefix"],
        int(meta["max_tokens"]),
    )


def document_text(article):
    """The text of an article that is embedded: its title, then its text."""
    return f"{article['title']}\n{article['text']}"


def terms(connection, query):
    """The words of `query` as the index has them, in the order of the dictionary.

    The query goes through the tokenizer of `articles_fts` inside SQLite: it is put into a
    temporary FTS5 table with the same tokenizer, and its words are read from the vocabulary of
    that table. So the words are the base forms of the content words of the query: for
    地震が起きました, they are 地震 and 起きる.

    Splitting the query with the very tokenizer of the index matters: a word that is split in
    another way than the index split it is never found.
    """
    # The two tables are made at the first call. They are in the schema `temp`, which belongs
    # to this connection and is gone when it closes, so they can be made, and written, on a
    # database that is opened read-only.
    if connection.execute("SELECT 1 FROM temp.sqlite_master WHERE name = 'query_fts'").fetchone() is None:
        config = get_meta(connection)["config"]
        connection.executescript(
            f"""
            CREATE VIRTUAL TABLE temp.query_fts USING fts5(text, tokenize = {tokenize_option(config)});
            -- fts5vocab shows the words of an FTS5 table as rows: one row for each word.
            CREATE VIRTUAL TABLE temp.query_terms USING fts5vocab(temp, query_fts, row);
            """
        )
    connection.execute("DELETE FROM temp.query_fts")
    connection.execute("INSERT INTO temp.query_fts (text) VALUES (?)", (query,))
    result = [term for (term,) in connection.execute("SELECT term FROM temp.query_terms ORDER BY term")]
    connection.execute("DELETE FROM temp.query_fts")
    connection.commit()
    return result


def quoted(term):
    """`term` as a string of an FTS5 query, in double quotes.

    A query of FTS5 has a syntax of its own: AND, OR, NOT, `*`, `:` and others mean something
    in it. In double quotes, a word is a word and nothing else; a double quote inside is written
    twice.
    """
    return '"' + term.replace('"', '""') + '"'


def keyword(connection, query_terms, limit):
    """The articles that have one of `query_terms` or more, best first.

    Each is a tuple of the id and the score, which is -bm25().

    BM25 is the usual score of a full-text search. An article scores higher when it has a word
    of the query more often, when the word is rare among all the articles, so that it tells
    more, and when the article is short, so that the word is a larger part of it. With OR, an
    article need not have every word, and one that has more of them scores higher.
    """
    if not query_terms:
        return []
    # `articles_fts MATCH ?` is the full-text search, with a query such as "地震" OR "津波".
    # bm25() of SQLite is lower for a better match, so the rows are sorted by it as it is, and
    # its sign is turned for the score that is shown, where higher is better.
    return connection.execute(
        """
        SELECT rowid, -bm25(articles_fts)
        FROM articles_fts WHERE articles_fts MATCH ?
        ORDER BY bm25(articles_fts), rowid LIMIT ?
        """,
        (match_query(query_terms), limit),
    ).fetchall()


def match_query(query_terms):
    """The query of FTS5 for an OR of `query_terms`, such as `"地震" OR "津波"`."""
    return " OR ".join(quoted(term) for term in query_terms)


def snippets(connection, query_terms, ids):
    """For each of `ids` that has one of `query_terms`, a piece of its text with MARK_START and
    MARK_END around the words that match.

    To make a snippet, FTS5 reads the text of the article and tokenizes it again, which costs
    far more than the search itself. So the snippets are made here, for the few articles that
    are shown, and not in `keyword`, for the hundred that the hybrid takes: that made the hybrid
    several times faster.
    """
    if not query_terms or not ids:
        return {}
    # The 1 of snippet() is the column to take the piece from: the text, the title being the
    # column 0. `IN (?, ?, ...)` gets one placeholder for each id.
    return dict(
        connection.execute(
            f"""
            SELECT rowid, snippet(articles_fts, 1, ?, ?, '…', ?)
            FROM articles_fts WHERE articles_fts MATCH ? AND rowid IN ({", ".join("?" * len(ids))})
            """,
            (MARK_START, MARK_END, SNIPPET_TOKENS, match_query(query_terms), *ids),
        )
    )


def vector(connection, embedding, limit):
    """The `limit` articles nearest to `embedding`, nearest first: tuples of the id and the cosine
    distance.

    This is a k-nearest-neighbour (KNN) search. vec0 compares the query with every vector of
    the table, which is exact, and fast enough for some thousands of articles.
    """
    # `embedding MATCH ?` with `k = ?` is how vec0 is asked for the k nearest vectors. It takes
    # ORDER BY distance alone; articles at the same distance are put in the order of their ids
    # here, so that the same search always gives the same order.
    return sorted(
        connection.execute(
            "SELECT rowid, distance FROM articles_vec WHERE embedding MATCH ? AND k = ? ORDER BY distance",
            (sqlite_vec.serialize_float32(list(embedding)), limit),
        ).fetchall(),
        key=lambda row: (row[1], row[0]),
    )


def rrf(rankings, k=RRF_K):
    """The reciprocal rank fusion of `rankings`, each a list of ids, best first.

    The score of an id is the sum of 1 / (k + place) over the rankings that have it, the place of
    the first being 1. The result has the pairs of an id and its score, best first; among equals,
    the one with the best place in any ranking comes first, then the smallest id.

    The scores of the two ways cannot be added as they are: a BM25 score may be 12.3 and a
    cosine distance 0.21, on scales that have nothing in common. RRF uses the places alone, so
    it needs no scale. With k = 60, the first of a ranking gives 1/61, about 0.0164, and the
    tenth 1/70, about 0.0143. An article at the tenth place of both rankings scores 2/70, about
    0.0286, and passes one that is the first of one ranking and missing from the other: being
    found by both ways counts for more than being the best of one.
    """
    scores, best = {}, {}
    for ranking in rankings:
        for place, name in enumerate(ranking, start=1):
            scores[name] = scores.get(name, 0.0) + 1 / (k + place)
            best[name] = min(best.get(name, place), place)
    # The key of the sort is a tuple, compared part by part: the score first, the higher the
    # better, hence the minus; then the best place; then the id.
    return sorted(scores.items(), key=lambda item: (-item[1], best[item[0]], item[0]))


def segments(snippet):
    """`snippet` as a list of pairs of a piece of text and whether it is a word that matches, so
    that a page can mark the words without reading the text as HTML.

    For "大きな\\x02地震\\x03が", the result is [["大きな", False], ["地震", True], ["が", False]].
    """
    result = []
    # Every piece after the first starts with a word that matches, up to MARK_END.
    for index, piece in enumerate(snippet.split(MARK_START)):
        if index == 0:
            matched, rest = "", piece
        else:
            matched, _, rest = piece.partition(MARK_END)
        if matched:
            result.append([matched, True])
        if rest:
            result.append([rest, False])
    return result


def search(connection, embedder, query, mode="hybrid", limit=10):
    """Searches the articles for `query` in the way `mode`, and gives a dictionary for JSON.

    `terms` has the words of the query that the keywords look for. Each of `results` has the
    article, a snippet, its `score` in the way of the search, and under `keyword` and `vector` its
    place and its score in each ranking that the way made, or None.
    """
    if mode not in MODES:
        raise ValueError(f"a way to search that is not one of {MODES}: {mode}")

    # 1. The rankings. The keywords and the vectors each make one, as deep as the results that
    #    are shown; the hybrid makes both, deeper, to fuse them.
    depth = CANDIDATES if mode == "hybrid" else limit
    query_terms, by_keyword, by_vector = [], [], []
    if mode in ("keyword", "hybrid"):
        query_terms = terms(connection, query)
        by_keyword = keyword(connection, query_terms, depth)
    if mode in ("vector", "hybrid"):
        by_vector = vector(connection, embedder.query(query), depth)

    # 2. For each id, where it is in each ranking.
    keyword_of = {
        name: {"place": place, "score": score} for place, (name, score) in enumerate(by_keyword, start=1)
    }
    vector_of = {
        name: {"place": place, "distance": distance}
        for place, (name, distance) in enumerate(by_vector, start=1)
    }

    # 3. The order of the results, as pairs of an id and a score, higher being better: -bm25()
    #    for the keywords, the cosine similarity (1 - distance) for the vectors, and the score
    #    of RRF for the hybrid.
    if mode == "keyword":
        ranked = by_keyword
    elif mode == "vector":
        ranked = [(name, 1 - distance) for name, distance in by_vector]
    else:
        ranked = rrf([[name for name, _ in by_keyword], [name for name, _ in by_vector]])
    ranked = ranked[:limit]

    # 4. The articles of the first `limit` of them, read from `articles` by their ids, with a
    #    snippet for those that the keywords found.
    snippet_of = snippets(connection, query_terms, [name for name, _ in ranked if name in keyword_of])
    results = []
    for name, score in ranked:
        title, opening, long, categories, created = connection.execute(
            "SELECT title, substr(text, 1, ?), length(text) > ?, categories, created FROM articles WHERE id = ?",
            (OPENING_CHARACTERS, OPENING_CHARACTERS, name),
        ).fetchone()
        found = keyword_of.get(name)
        results.append(
            {
                "id": name,
                "title": title,
                # Wikinews shows the page of an id at this address.
                "url": f"https://ja.wikinews.org/?curid={name}",
                "created": created,
                "categories": json.loads(categories),
                # The keywords give a snippet around the words that match. An article that the
                # vectors alone found has no such word, and shows the opening of its text.
                "snippet": segments(snippet_of[name]) if found else [[opening + ("…" if long else ""), False]],
                "score": score,
                "keyword": found,
                "vector": vector_of.get(name),
            }
        )
    return {"query": query, "mode": mode, "terms": query_terms, "results": results}
