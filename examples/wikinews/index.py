"""Downloads the dump of the search index of the Japanese Wikinews, and makes the database that
server.py searches: the articles, their FTS5 indexes with lindera_tokenizer, of the words and of
the dependency pairs, and their embeddings.

The dump is the latest of https://dumps.wikimedia.org/other/cirrus_search_index/, which has the
text of each article without its markup. It is kept in examples/wikinews/data/, and is not
downloaded again when it is there; --dump gives files that are at hand instead.

The tokenizer needs a dictionary, and the dependency filter a model. The script downloads both,
IPADIC and the model for it, from the release of Lindera of the version that the extension was
built with, into examples/wikinews/data/ too. So the extension needs neither inside it, and is
built with the dependency filter alone (cargo build --release --features=dependency).

Run it from the root of the repository:

    python examples/wikinews/index.py --extension target/release/liblindera_sqlite.so

What it does, in the order of `main`:

1. finds the latest dump in the listing of the server, and downloads it;
2. downloads the dictionary and the model of the dependency filter (`resources`), and writes
   the configurations of the tokenizers that name them (`search.write_configurations`);
3. reads the articles out of the dump (`search.read_dump`);
4. loads the embedding model;
5. makes the tables (`search.create_schema`), and for each article writes the row, the words
   and the dependency pairs of its title and its text into the FTS5 indexes, and its embedding
   (`search.insert_articles`).

Indexing is the slow part, done once; a search then reads what was prepared here.
"""

import argparse
import bz2
import re
import sys
import time
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

import search

HERE = Path(__file__).resolve().parent

# Where the dump and the database go.
DATA = HERE / "data"
DATABASE = DATA / "wikinews.db"

# The listing of the dumps, by date, and the search index of the articles of the Japanese Wikinews.
DUMPS = "https://dumps.wikimedia.org/other/cirrus_search_index/"
INDEX = "jawikinews_content"

# What the script tells the server of the dumps that it is. The sites of Wikimedia ask a script
# to say what it is in the header User-Agent, and may refuse one that does not. If you run the
# example often, give your own with --user-agent, with a way to reach you.
USER_AGENT = "wikinews-search-example/1.0 (a script that downloads one dump of jawikinews)"

# The files that Lindera publishes with each of its releases, for the version `{version}`. Among
# them are its dictionaries, built, and the models of its dependency filter, one for each
# dictionary. A dictionary and the code that reads it have to be of the same version: the format
# of the files may change from one to the next.
RELEASE = "https://github.com/lindera/lindera/releases/download/v{version}/"

# The archive of each of the two, and the file or the directory inside it that a configuration
# names: for the dictionary the directory itself, for the model one file of it.
DICTIONARY = ("lindera-ipadic-{version}.zip", "lindera-ipadic")
DEPENDENCY_MODEL = ("lindera-dependency-ipadic-{version}.zip", "lindera-dependency-ipadic/dependency.model")

# The longest input of the embedding model, in tokens: the rest of a longer article is not
# embedded. With 2048, 13 of the 4,111 articles of the dump of 20261129 are cut; with 512, more
# than half of them would be.
MAX_TOKENS = 2048

# The number of articles that are embedded and written at a time. After each chunk, the script
# commits and prints how far it is.
CHUNK = 256


def fetch(url, user_agent):
    """The response to a GET of `url`, to read."""
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": user_agent}))


def latest_dump(user_agent):
    """The date of the latest complete dump of the index, and the URLs of its files.

    The server keeps the dumps of the last weeks, each in a directory named by its date, such
    as 20261129/, so the address of the latest changes every week. The script reads the listing
    of the directories, which is a page of HTML with a link for each, and tries the dates from
    the latest.
    """
    with fetch(DUMPS, user_agent) as response:
        listing = response.read().decode("utf-8")
    # The dates are the links of eight digits. As strings of the same length, they sort in the
    # order of time.
    for date in sorted(set(re.findall(r'href="(\d{8})/"', listing)), reverse=True):
        directory = f"{DUMPS}{date}/index_name%3D{INDEX}/"
        try:
            with fetch(directory, user_agent) as response:
                files = response.read().decode("utf-8")
        except urllib.error.HTTPError as error:
            if error.code == 404:
                continue
            raise
        names = sorted(set(re.findall(rf'href="({INDEX}-{date}-\d{{5}}\.json\.bz2)"', files)))
        # The dump of a date is complete when its directory has the file _SUCCESS.
        if names and 'href="_SUCCESS"' in files:
            return date, [directory + name for name in names]
    sys.exit(f"no complete dump of {INDEX} under {DUMPS}")


def download(urls, directory, user_agent):
    """Downloads the files of `urls` into `directory`, but for those that are there, and gives
    their paths."""
    directory.mkdir(parents=True, exist_ok=True)
    paths = []
    for url in urls:
        path = directory / url.rsplit("/", 1)[1]
        if path.is_file():
            print(f"{path} is there already")
        else:
            print(f"Downloading {url}")
            # The file is written under another name, and renamed when it is whole: a download
            # that is interrupted then leaves no file that looks complete. It is read and
            # written a megabyte (1 << 20 bytes) at a time, so that a large file does not have
            # to fit in memory.
            partial = path.with_name(path.name + ".part")
            with fetch(url, user_agent) as response, open(partial, "wb") as file:
                while block := response.read(1 << 20):
                    file.write(block)
            partial.rename(path)
        paths.append(path)
    return paths


def lindera_version():
    """The version of Lindera that the extension is built with.

    Cargo writes the versions that a build really took into Cargo.lock, so that file is right
    when it is there. Before the first build it is not: then the version is the one that
    Cargo.toml asks for, which a build takes unless a later one has come out.
    """
    lock = search.ROOT / "Cargo.lock"
    if lock.is_file():
        found = re.search(r'^name = "lindera"\nversion = "([^"]+)"', lock.read_text(encoding="utf-8"), re.M)
        if found:
            return found.group(1)
    found = re.search(r'^lindera = "([^"]+)"', (search.ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)
    if not found:
        sys.exit("the version of lindera is in neither Cargo.lock nor Cargo.toml: give --lindera-version")
    return found.group(1)


def resource_paths(version, directory=DATA):
    """Where the dictionary and the model of the dependency filter of Lindera `version` are,
    once `resources` has downloaded them into `directory`."""
    unpacked = directory / f"lindera-{version}"
    return unpacked / DICTIONARY[1], unpacked / DEPENDENCY_MODEL[1]


def resources(version, directory, user_agent, wanted=(True, True)):
    """Downloads the dictionary and the model of the dependency filter of Lindera `version` into
    `directory`, but for what is there, and gives their paths. `wanted` tells which of the two
    to download: the caller has the other at hand."""
    dictionary, model = resource_paths(version, directory)
    for (archive, _), path, want in ((DICTIONARY, dictionary, wanted[0]), (DEPENDENCY_MODEL, model, wanted[1])):
        if not want:
            continue
        if path.exists():
            print(f"{path} is there already")
            continue
        url = RELEASE.format(version=version) + archive.format(version=version)
        try:
            (downloaded,) = download([url], directory, user_agent)
        except urllib.error.HTTPError as error:
            sys.exit(f"{url}: {error}. Is {version} the version of Lindera of the build? --lindera-version gives another")
        # An archive of ZIP holds files under their paths. extractall writes them under the
        # directory it is given, and makes a path that would lead out of it, such as one with
        # `..`, stay inside.
        with zipfile.ZipFile(downloaded) as files:
            files.extractall(path=directory / f"lindera-{version}")
        if not path.exists():
            sys.exit(f"{downloaded} has no {path.name}")
    return dictionary, model


def articles_of(paths):
    """The articles of the files of a dump, compressed with bzip2 or not."""
    for path in paths:
        # bz2.open reads a compressed file line by line as it decompresses it, without writing
        # the decompressed file anywhere.
        opener = bz2.open if path.suffix == ".bz2" else open
        with opener(path, "rt", encoding="utf-8") as lines:
            yield from search.read_dump(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--extension", required=True, help="the built extension of lindera-sqlite")
    parser.add_argument("--database", type=Path, default=DATABASE, help=f"the database to make (default: {DATABASE})")
    parser.add_argument("--dump", type=Path, nargs="+", help="the files of a dump at hand, instead of a download")
    parser.add_argument("--model", default=search.MODEL, help=f"the embedding model (default: {search.MODEL})")
    parser.add_argument("--revision", help="the revision of the model (default: a fixed one for the default model)")
    parser.add_argument("--query-prefix", default=search.QUERY_PREFIX, help="what the model wants before a query")
    parser.add_argument("--document-prefix", default=search.DOCUMENT_PREFIX, help="what the model wants before a document")
    parser.add_argument("--max-tokens", type=int, default=MAX_TOKENS, help=f"the longest input of the model, in tokens (default: {MAX_TOKENS})")
    parser.add_argument("--batch-size", type=int, default=16, help="the number of articles that the model takes at a time (default: 16)")
    parser.add_argument("--limit", type=int, help="index the first articles of the dump alone, to try the example")
    parser.add_argument("--lindera-version", help="the version of Lindera whose dictionary and dependency model are downloaded (default: that of the build)")
    parser.add_argument("--dictionary", help=f"the directory of a dictionary at hand, or {search.EMBEDDED} for an extension built with embed-ipadic, instead of a download")
    parser.add_argument("--dependency-model", help=f"the file of a model of the dependency filter at hand, or {search.EMBEDDED} for an extension built with embed-dependency-ipadic, instead of a download")
    parser.add_argument("--user-agent", default=USER_AGENT, help="the User-Agent of the download")
    parser.add_argument("--force", action="store_true", help="make the database again when it is there already")
    args = parser.parse_args()

    if args.database.exists() and not args.force:
        sys.exit(f"{args.database} is there already: give --force to make it again")
    revision = args.revision or (search.REVISION if args.model == search.MODEL else None)

    if args.dump:
        paths = args.dump
    else:
        _, urls = latest_dump(args.user_agent)
        paths = download(urls, DATA, args.user_agent)
    date = re.search(r"-(\d{8})-", paths[0].name)

    # The dictionary and the model: those that were given, or else those of the release of
    # Lindera. The configurations that name them go beside the database, which names them in
    # turn, so that server.py finds them without being told.
    dictionary, dependency_model = args.dictionary, args.dependency_model
    if dictionary is None or dependency_model is None:
        version = args.lindera_version or lindera_version()
        downloaded = resources(version, DATA, args.user_agent, (dictionary is None, dependency_model is None))
        dictionary, dependency_model = dictionary or downloaded[0], dependency_model or downloaded[1]
    configurations = search.write_configurations(args.database.parent / "config", dictionary, dependency_model)

    articles = list(articles_of(paths))
    if args.limit is not None:
        articles = articles[: args.limit]
    print(f"{len(articles)} articles")

    print(f"Loading {args.model}")
    embedder = search.SentenceEmbedder(
        args.model, revision, args.query_prefix, args.document_prefix, args.max_tokens
    )

    # The database is made under another name, and takes its own when it is complete. With
    # --force, the one that is there is replaced at that moment, in one step: a server that has
    # it open goes on reading the old file until it is started again.
    args.database.parent.mkdir(parents=True, exist_ok=True)
    partial = args.database.with_name(args.database.name + ".part")
    partial.unlink(missing_ok=True)
    connection = search.connect(partial, args.extension)
    search.create_schema(connection, embedder.dimension, configurations)
    search.set_meta(
        connection,
        {
            "dump": date.group(1) if date else "",
            "model": args.model,
            "revision": revision or "",
            "query_prefix": args.query_prefix,
            "document_prefix": args.document_prefix,
            "max_tokens": args.max_tokens,
            "dictionary": dictionary,
            "dependency_model": dependency_model,
        },
    )

    started = time.perf_counter()
    for start in range(0, len(articles), CHUNK):
        chunk = articles[start : start + CHUNK]
        # Embedding is where most of the time goes: the model reads every article. Splitting
        # the texts into words and parsing their dependencies for the FTS5 indexes, inside
        # insert_articles, takes less.
        embeddings = embedder.documents(
            [search.document_text(article) for article in chunk], batch_size=args.batch_size
        )
        search.insert_articles(connection, chunk, embeddings)
        # One transaction for a chunk: committing after every row would make SQLite wait for
        # the disk each time, and be much slower.
        connection.commit()
        print(f"{start + len(chunk)} / {len(articles)} in {time.perf_counter() - started:.0f} s", flush=True)
    # A command of FTS5, written as an INSERT into the column of the name of the table: it
    # merges the pieces that the index was written in into one, which makes the searches faster.
    for table in search.INDEXES:
        connection.execute(f"INSERT INTO {table} ({table}) VALUES ('optimize')")
    connection.commit()

    # The tables have to agree: one row, one entry of the index of the words and one embedding
    # for each article. The number of different dependency pairs tells that the indexes of the
    # pairs were filled.
    counts = [
        connection.execute(f"SELECT count(*) FROM {table}").fetchone()[0]
        for table in ("articles", "articles_fts", "articles_vec")
    ]
    (different,) = connection.execute("SELECT count(DISTINCT term) FROM articles_pairs_vocabulary").fetchone()
    connection.close()
    partial.replace(args.database)
    print(
        f"{args.database}: {counts[0]} articles, {counts[1]} in the FTS5 index, {counts[2]} embeddings, "
        f"{different} different dependency pairs"
    )


if __name__ == "__main__":
    main()
