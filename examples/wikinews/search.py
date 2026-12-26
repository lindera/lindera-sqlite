"""What index.py and server.py share: the database of the articles of Wikinews, and the three ways
to search it.

The database is one SQLite file with:

- `articles`: the articles, with the id of the page on Wikinews as the key;
- `articles_fts`: an FTS5 table of the titles and the texts, with lindera_tokenizer and the
  configuration examples/ipadic.yml, which indexes the base forms of the content words;
- `articles_pairs` and `articles_particles`: two more FTS5 tables of the same titles and texts,
  which index, in place of the words, the dependency pairs that Lindera finds between them;
- `articles_vec`: a vec0 table of sqlite-vec with one embedding for each article;
- `meta`: the dump and the embedding model that the database was made with.

The ways to search are:

- the keywords: an OR of the words of the query, ranked by bm25();
- the vectors: the articles nearest to the embedding of the query, by the cosine distance;
- the hybrid: reciprocal rank fusion (RRF) of the two rankings.

With the dependencies on, the keywords also raise an article for each dependency pair of the
query that it has.

What a dependency pair is: in a Japanese sentence, each bunsetsu, a content word with the
particles that follow it, depends on a later one. In 犬が人を噛んだ, 犬が and 人を both depend
on 噛んだ. Lindera finds these dependencies, and the extension turns each into a token, a pair:

- `犬>噛む` and `人>噛む`: the word that depends, and the word it depends on, in their base forms;
- `犬/が>噛む` and `人/を>噛む`: the same with the particle, which tells who bites from who is
  bitten. 人が犬を噛んだ has the same words, and the same pairs of the first form, but its pairs
  of the second form are `人/が>噛む` and `犬/を>噛む`.

The words alone say that an article has 犬, 人 and 噛む somewhere; a pair says that they relate
as they do in the query.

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
The dictionary, IPADIC, and the model of the dependencies are files that index.py downloads;
the configurations of the three FTS5 tables name them by their paths (`write_configurations`).
"""

import json
import sqlite3
from pathlib import Path

import sqlite_vec

# The configuration of lindera_tokenizer for the table of the titles and the texts: that of the
# other examples. It keeps the nouns, the verbs and the adjectives, and turns each into its base
# form: 起きた and 起きます are both indexed as 起きる, so a query with one form finds a text with
# another, and particles such as が and を, which every text has, are left out of the index.
ROOT = Path(__file__).resolve().parent.parent.parent
CONFIG = ROOT / "examples" / "ipadic.yml"

# The configurations of the two tables of the dependency pairs, those of the section "Index the
# pairs" of the documentation of the repository. Each runs the dependency filter of Lindera
# and replaces the words by the pairs: of the form `頭痛>治す` for the first, and with the
# particle, `頭痛/を>治す`, for the second. The extension has to be built with the dependency
# filter for them: the feature dependency.
PAIRS_CONFIG = ROOT / "resources" / "lindera-dependency-pairs.yml"
PARTICLES_CONFIG = ROOT / "resources" / "lindera-dependency-pairs-particle.yml"

# The three FTS5 tables, each with the configuration of its tokenizer as the repository has it.
# They index the same titles and texts, each in its own way, as three fields with three
# analyzers would in a search engine.
INDEXES = {
    "articles_fts": CONFIG,
    "articles_pairs": PAIRS_CONFIG,
    "articles_particles": PARTICLES_CONFIG,
}

# Where the configurations of the repository say that the dictionary, and the model of the
# dependency filter, are: inside the extension, which is so when it is built with the features
# embed-ipadic and embed-dependency-ipadic. The example reads the two from files instead, which
# index.py downloads, so that the extension is small and quick to build, and so that the
# dictionary can be changed without building again. `write_configurations` puts the paths of
# the files in place of this value.
EMBEDDED = "embedded://ipadic"
BACKSLASH = chr(92)

# What the keywords add to the score of an article, with the dependencies on, for each pair of
# the query that it has: 1 for a pair without the particle, and 0.05 more when it has the pair
# with the particle too. These are the weights that the repository measured on a set of quiz
# questions (the page "Measuring the Weights" of its documentation): there, a constant for each
# pair raised the quality of the ranking a little, and reliably, over the words alone.
WEIGHT_PAIR = 1.0
WEIGHT_PARTICLE = 0.05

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


def write_configurations(directory, dictionary, model):
    """Writes into `directory` the configurations of the three indexes, for the dictionary at
    `dictionary` and the model of the dependency filter at `model`, and gives the path of the
    configuration of each index.

    Each is the configuration of the repository with two values changed: `dictionary:`, which
    names the directory of a dictionary of Lindera, and `model:` of the dependency filter, which
    names the file of its model. Everything else, the filters and their order, is as the
    repository has it. `dictionary` and `model` may also be EMBEDDED, for an extension that was
    built with the dictionary and the model inside.
    """
    directory = Path(directory)
    directory.mkdir(parents=True, exist_ok=True)
    values = {"dictionary": dictionary, "model": model}
    for name, value in values.items():
        if str(value) != EMBEDDED:
            # A path that is not absolute would be read from the directory where the process
            # that loads the extension runs, which is not always the same.
            values[name] = Path(value).resolve()
        # The value goes between double quotes in a file of YAML, where a quote or a backslash
        # would mean something else.
        if '"' in str(values[name]) or BACKSLASH in str(values[name]):
            raise ValueError(f"a quote or a backslash in the path of the {name}: {values[name]}")
    configurations = {}
    for table, source in INDEXES.items():
        text = Path(source).read_text(encoding="utf-8")
        for name, value in values.items():
            text = text.replace(f'{name}: "{EMBEDDED}"', f'{name}: "{value}"')
        # The value must be gone, unless it was asked for: a configuration that kept it, because
        # the file of the repository came to write it in another way, would fail later, and
        # less clearly.
        if EMBEDDED in text and EMBEDDED not in map(str, values.values()):
            raise ValueError(f"{source} names {EMBEDDED} in a way that is not known here")
        # The comments of the file of the repository come along, and speak of an embedded
        # dictionary: a line at the top says what the copy is.
        header = (
            f"# Written by examples/wikinews for the table {table}: a copy of {Path(source).name} of the\n"
            "# repository, with its dictionary and the model of its dependency filter as named below.\n"
            "# The comments that follow are those of that file.\n"
        )
        configurations[table] = directory / f"{table}.yml"
        configurations[table].write_text(header + text, encoding="utf-8")
    return configurations


def create_schema(connection, dimension, configurations):
    """Makes the tables of an empty database, for embeddings of `dimension` numbers, with the
    configuration of each index that `write_configurations` gave."""
    options = {table: tokenize_option(configurations[table]) for table in INDEXES}
    connection.executescript(
        f"""
        -- The articles themselves. The tables below are indexes on them, and have the same id
        -- for the same article.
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
            content = 'articles', content_rowid = 'id', tokenize = {options['articles_fts']});

        -- The indexes of the dependency pairs: the same as above, but that their tokenizers
        -- give the pairs of a text, such as 地震>起きる, in place of its words. A search for a
        -- pair is then a full-text search like any other.
        CREATE VIRTUAL TABLE articles_pairs USING fts5(title, text,
            content = 'articles', content_rowid = 'id', tokenize = {options['articles_pairs']});
        CREATE VIRTUAL TABLE articles_particles USING fts5(title, text,
            content = 'articles', content_rowid = 'id', tokenize = {options['articles_particles']});

        -- Views of what the two indexes of the pairs hold: fts5vocab shows an FTS5 index as
        -- rows, here one row for each place where a token is, with the token in `term` and the
        -- id of the article in `doc`. They store nothing themselves. `keyword` reads from them
        -- the articles that have a pair.
        CREATE VIRTUAL TABLE articles_pairs_vocabulary USING fts5vocab(articles_pairs, instance);
        CREATE VIRTUAL TABLE articles_particles_vocabulary USING fts5vocab(articles_particles, instance);

        -- The embeddings: for each article, a vector of `dimension` floating-point numbers.
        -- With the cosine distance, two vectors that point the same way are at the distance 0,
        -- and the distance grows as the angle between them does; their lengths do not count.
        CREATE VIRTUAL TABLE articles_vec USING vec0(
            embedding float[{int(dimension)}] distance_metric=cosine);

        -- What the database was made with, as pairs of a key and a value.
        CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        """
    )
    # The configuration of each index, for `analyze`, which splits a query as the index does.
    set_meta(connection, {f"config_{table}": Path(configurations[table]).resolve() for table in INDEXES})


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
        # text are given to each of the three, with the same id. `articles_fts` indexes their
        # words, and the two others their dependency pairs, for which Lindera parses every
        # sentence: that is slower than splitting the words.
        for table in INDEXES:
            connection.execute(
                f"INSERT INTO {table} (rowid, title, text) VALUES (?, ?, ?)",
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


def analyze(connection, table, query):
    """The tokens that the index `table` makes of `query`, in the order of the dictionary.

    The query goes through the tokenizer of the index inside SQLite: it is put into a temporary
    FTS5 table with the same tokenizer, and its tokens are read from the vocabulary of that
    table. For 地震が起きました, `articles_fts` gives the words 地震 and 起きる, `articles_pairs`
    the pair 地震>起きる, and `articles_particles` the pair 地震/が>起きる.

    Splitting the query with the very tokenizer of the index matters: a word that is split in
    another way than the index split it is never found.
    """
    # The name of the table goes into the text of the statements below, so it has to be one of
    # the three that this file names, never a string from outside.
    if table not in INDEXES:
        raise ValueError(f"not an index: {table}")
    source, vocabulary = f"query_{table}", f"vocabulary_{table}"
    # The two tables are made at the first call. They are in the schema `temp`, which belongs
    # to this connection and is gone when it closes, so they can be made, and written, on a
    # database that is opened read-only.
    if connection.execute("SELECT 1 FROM temp.sqlite_master WHERE name = ?", (source,)).fetchone() is None:
        config = get_meta(connection)[f"config_{table}"]
        connection.executescript(
            f"""
            CREATE VIRTUAL TABLE temp.{source} USING fts5(text, tokenize = {tokenize_option(config)});
            -- fts5vocab shows the tokens of an FTS5 table as rows: one row for each token.
            CREATE VIRTUAL TABLE temp.{vocabulary} USING fts5vocab(temp, {source}, row);
            """
        )
    connection.execute(f"DELETE FROM temp.{source}")
    connection.execute(f"INSERT INTO temp.{source} (text) VALUES (?)", (query,))
    result = [term for (term,) in connection.execute(f"SELECT term FROM temp.{vocabulary} ORDER BY term")]
    connection.execute(f"DELETE FROM temp.{source}")
    connection.commit()
    return result


def terms(connection, query):
    """The words of `query` as the index of the words has them: the base forms of its content
    words."""
    return analyze(connection, "articles_fts", query)


def pairs(connection, query):
    """The dependency pairs of `query`: a dictionary with those without the particle under
    `articles_pairs`, and those with it under `articles_particles`, the names of the two indexes
    that have them."""
    return {table: analyze(connection, table, query) for table in ("articles_pairs", "articles_particles")}


def quoted(term):
    """`term` as a string of an FTS5 query, in double quotes.

    A query of FTS5 has a syntax of its own: AND, OR, NOT, `*`, `:` and others mean something
    in it. In double quotes, a word is a word and nothing else; a double quote inside is written
    twice.
    """
    return '"' + term.replace('"', '""') + '"'


def keyword(connection, query_terms, limit, query_pairs=None):
    """The articles that have one of `query_terms` or more, best first.

    Each is a tuple of the id, the score, the part of the score that the words give, which is
    -bm25(), and the list of the pairs of `query_pairs` that the article has. Without
    `query_pairs`, the dependencies are off: the score is that of the words, and the list empty.

    BM25 is the usual score of a full-text search. An article scores higher when it has a word
    of the query more often, when the word is rare among all the articles, so that it tells
    more, and when the article is short, so that the word is a larger part of it. With OR, an
    article need not have every word, and one that has more of them scores higher.

    With `query_pairs`, as `pairs` gives them, an article gets WEIGHT_PAIR more for each pair of
    the query that it has, and WEIGHT_PARTICLE more for each pair with the particle. The pairs
    reorder the articles that the words find, and find none by themselves: an article with the
    words of the query in the relation of the query comes above one that has the same words
    apart from each other.
    """
    if not query_terms:
        return []
    # `articles_fts MATCH ?` is the full-text search, with a query such as "地震" OR "津波".
    # bm25() of SQLite is lower for a better match, so the rows are sorted by it as it is, and
    # its sign is turned for the score that is shown, where higher is better.
    if query_pairs is None:
        rows = connection.execute(
            """
            SELECT rowid, -bm25(articles_fts)
            FROM articles_fts WHERE articles_fts MATCH ?
            ORDER BY bm25(articles_fts), rowid LIMIT ?
            """,
            (match_query(query_terms), limit),
        ).fetchall()
        return [(name, score, score, []) for name, score in rows]

    # With the pairs, the best by the words need not be the best in the end, so every article
    # that the words find is read, without LIMIT, and the list is cut after the pairs are added.
    words = dict(
        connection.execute(
            "SELECT rowid, -bm25(articles_fts) FROM articles_fts WHERE articles_fts MATCH ?",
            (match_query(query_terms),),
        )
    )
    # For each pair of the query, the articles that have it. A query has few pairs, so these
    # are few lookups.
    #
    # The pair is looked up in the vocabulary of the index, by equality, and not with MATCH:
    # FTS5 runs the string of a MATCH through the tokenizer, as it does a text, and the
    # tokenizer of these indexes would parse 地震>起きる as a sentence and make other pairs of
    # it, or none. The vocabulary has the tokens as they are stored.
    matched, bonus = {}, {}
    for table, weight in (("articles_pairs", WEIGHT_PAIR), ("articles_particles", WEIGHT_PARTICLE)):
        for pair in query_pairs.get(table, []):
            for (name,) in connection.execute(f"SELECT DISTINCT doc FROM {table}_vocabulary WHERE term = ?", (pair,)):
                if name in words:
                    matched.setdefault(name, []).append(pair)
                    bonus[name] = bonus.get(name, 0.0) + weight
    ranked = sorted(words, key=lambda name: (-(words[name] + bonus.get(name, 0.0)), name))
    return [
        (name, words[name] + bonus.get(name, 0.0), words[name], matched.get(name, []))
        for name in ranked[:limit]
    ]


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


def search(connection, embedder, query, mode="hybrid", limit=10, dependency=True):
    """Searches the articles for `query` in the way `mode`, and gives a dictionary for JSON.

    With `dependency`, the keywords, alone or in the hybrid, count the dependency pairs of the
    query too. The vectors do not use them, so `dependency` changes nothing in the way `vector`.

    `terms` has the words of the query that the keywords look for, and `pairs` its dependency
    pairs, when they are used. Each of `results` has the article, a snippet, its `score` in the
    way of the search, and under `keyword` and `vector` its place and its score in each ranking
    that the way made, or None. `keyword` also has `words`, the part of the score that the words
    give, and `pairs`, the pairs of the query that the article has.
    """
    if mode not in MODES:
        raise ValueError(f"a way to search that is not one of {MODES}: {mode}")

    # 1. The rankings. The keywords and the vectors each make one, as deep as the results that
    #    are shown; the hybrid makes both, deeper, to fuse them.
    depth = CANDIDATES if mode == "hybrid" else limit
    dependency = dependency and mode != "vector"
    query_terms, query_pairs, by_keyword, by_vector = [], None, [], []
    if mode in ("keyword", "hybrid"):
        query_terms = terms(connection, query)
        if dependency:
            query_pairs = pairs(connection, query)
        by_keyword = keyword(connection, query_terms, depth, query_pairs)
    if mode in ("vector", "hybrid"):
        by_vector = vector(connection, embedder.query(query), depth)

    # 2. For each id, where it is in each ranking.
    keyword_of = {
        name: {"place": place, "score": score, "words": words, "pairs": matched}
        for place, (name, score, words, matched) in enumerate(by_keyword, start=1)
    }
    vector_of = {
        name: {"place": place, "distance": distance}
        for place, (name, distance) in enumerate(by_vector, start=1)
    }

    # 3. The order of the results, as pairs of an id and a score, higher being better: -bm25()
    #    for the keywords, the cosine similarity (1 - distance) for the vectors, and the score
    #    of RRF for the hybrid.
    if mode == "keyword":
        ranked = [(name, score) for name, score, _, _ in by_keyword]
    elif mode == "vector":
        ranked = [(name, 1 - distance) for name, distance in by_vector]
    else:
        ranked = rrf([[name for name, _, _, _ in by_keyword], [name for name, _ in by_vector]])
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
    return {
        "query": query,
        "mode": mode,
        "dependency": dependency,
        "terms": query_terms,
        # The pairs of the query, those without the particle first.
        "pairs": [pair for table in ("articles_pairs", "articles_particles") for pair in query_pairs[table]]
        if query_pairs
        else [],
        "results": results,
    }
