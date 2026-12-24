"""Compares, on SQLite, the ways to search the documents of the example dependency_pairs for its
queries: full-text search with FTS5 and lindera_tokenizer, the dependency pairs, vector search
with sqlite-vec and two embedding models, and three hybrid ways.

For each query, it ranks the 20 documents by:

- the words: an OR of the bunsetsu of the query, by -bm25(), as the way OR of the example;
- the words and the pairs: OR + pairs of the example, with 1 added for each pair A of the query
  that a document has, and 0.05 for each pair B;
- the vector search, for each embedding model: the cosine distance of the embeddings;
- RRF, for each model: the sum of 1 / (k + place) over the places of the words and the pairs and
  of the vector search, with k = 60, a document that the words do not find getting nothing from
  them;
- the top N of the vector search by pairs, for each model: the N nearest documents, ordered by the
  number of pairs of the query that they have, A and B, the nearest first among equals;
- the reranker, for each model: the same N documents, ordered by the score of a cross-encoder for
  the query and the document.

The bunsetsu and the pairs are made with the Python package of Lindera, as the Rust example makes
them (examples/rust/src/pairs.rs), with the IPADIC dictionary and the model of the dependency filter
of a release of Lindera. The documents and the queries are those of examples/documents.tsv and
examples/queries.tsv, which the Rust example reads too. The 20 documents of a handmade example show
how the ways work, not how well.

Run it from the root of the repository, with the extension built with IPADIC, and the dictionary
and the model of Lindera, which `make dictionary` downloads:

    python examples/python/compare.py --extension target/release/liblindera_sqlite.so \
        --dictionary .tmp/dictionaries/7.4.3/lindera-ipadic \
        --model .tmp/dictionaries/7.4.3/lindera-dependency-ipadic/dependency.model
"""

import argparse
import sqlite3
from pathlib import Path

import lindera
import sqlite_vec
from sentence_transformers import CrossEncoder, SentenceTransformer

# The directory of the files that both examples read, the Rust one and this one.
EXAMPLES = Path(__file__).resolve().parent.parent


def rows(path, fields):
    """The rows of a TSV file of the examples, after its header, each a tuple of `fields` fields."""
    result = []
    for line in path.read_text(encoding="utf-8").splitlines()[1:]:
        if line:
            row = tuple(line.split("\t"))
            if len(row) != fields:
                raise ValueError(f"a row of {fields} fields in {path}: {row}")
            result.append(row)
    return result


# The documents, with their names, and the queries, with their names and their intents.
DOCUMENTS = rows(EXAMPLES / "documents.tsv", 2)
QUERIES = rows(EXAMPLES / "queries.tsv", 3)

# The weights of OR + pairs of the Rust example (WEIGHT_A and WEIGHT_B of
# examples/rust/src/bin/dependency_pairs.rs).
WEIGHT_A = 1.0
WEIGHT_B = 0.05

# The number of the nearest documents that the two last ways reorder, and the constant of RRF.
TOP_N = 10
RRF_K = 60

# The embedding models: a name for the output, the model, its revision on the Hugging Face Hub,
# and the prefixes that its card gives for a query and for a document.
EMBEDDERS = [
    (
        "multilingual-e5-base",
        "intfloat/multilingual-e5-base",
        "d128750597153bb5987e10b1c3493a34e5a4502a",
        "query: ",
        "passage: ",
    ),
    (
        "ruri-v3-310m",
        "cl-nagoya/ruri-v3-310m",
        "18b60fb8c2b9df296fb4212bb7d23ef94e579cd3",
        "検索クエリ: ",
        "検索文書: ",
    ),
]
RERANKER = ("cl-nagoya/ruri-v3-reranker-310m", "bb46934ee9ed09f850b9fcff17501b3ef7ddb2b3")

# The columns of IPADIC that the pairs read: the part of speech and the base form.
PART_OF_SPEECH, BASE_FORM = 0, 6

# The configuration of lindera_tokenizer for the table of the text, that of the example.
CONFIG = EXAMPLES / "ipadic.yml"


def analyzer(dictionary, model):
    """The tokenizer of Lindera with the filter japanese_dependency."""
    return (
        lindera.TokenizerBuilder()
        .set_dictionary(dictionary)
        .append_token_filter("japanese_dependency", {"model": model})
        .build()
    )


def base_form(token):
    """The base form of a token, or its surface for an unknown word or a word without one."""
    if token.is_unknown:
        return token.surface
    value = token.get_detail(BASE_FORM)
    return value if value and value != "*" else token.surface


def pairs(tokenizer, text):
    """The bunsetsu of `text`, and its pairs A and B, as the example makes them.

    The word of a bunsetsu is the base form of its head word, and its particle the surface of its
    function word when that is a particle (助詞). Each bunsetsu that depends on another gives a
    pair A, `<word>><head word>`, and a pair B with its particle, `<word>/<particle>><head word>`.
    """
    bunsetsu = {}
    for token in tokenizer.tokenize(text):
        dependency = token.dependency
        entry = bunsetsu.setdefault(
            (dependency.sentence, dependency.bunsetsu),
            {"text": "", "head": dependency.head, "word": None, "particle": None},
        )
        entry["text"] += token.surface
        if dependency.role in ("head", "head_function"):
            entry["word"] = base_form(token)
        elif dependency.role == "function" and token.get_detail(PART_OF_SPEECH) == "助詞":
            entry["particle"] = token.surface
    texts, a, b = [], set(), set()
    for (sentence, _), dependent in sorted(bunsetsu.items()):
        texts.append(dependent["text"])
        head = bunsetsu.get((sentence, dependent["head"]))
        if dependent["head"] is not None and head and dependent["word"] and head["word"]:
            a.add(f"{dependent['word']}>{head['word']}")
            if dependent["particle"]:
                b.add(f"{dependent['word']}/{dependent['particle']}>{head['word']}")
    return texts, a, b


def quoted(text):
    """`text` as a string of an FTS5 query, in double quotes."""
    return '"' + text.replace('"', '""') + '"'


def connect(extension):
    """A database in memory with the extension of lindera-sqlite and sqlite-vec."""
    connection = sqlite3.connect(":memory:")
    connection.enable_load_extension(True)
    connection.load_extension(str(extension), entrypoint="lindera_fts5_tokenizer_init")
    sqlite_vec.load(connection)
    connection.enable_load_extension(False)
    return connection


def places(ranking):
    """The place of each document of `ranking`, a list of names, best first."""
    return {name: place for place, name in enumerate(ranking, start=1)}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--extension", required=True, help="the built extension of lindera-sqlite")
    parser.add_argument("--dictionary", required=True, help="the IPADIC dictionary of Lindera")
    parser.add_argument("--model", required=True, help="the model of japanese_dependency")
    args = parser.parse_args()

    tokenizer = analyzer(args.dictionary, args.model)
    connection = connect(Path(args.extension).resolve())
    connection.executescript(
        f"""
        CREATE VIRTUAL TABLE docs USING fts5(name UNINDEXED, text,
            tokenize = "lindera_tokenizer config '{CONFIG}'");
        CREATE TABLE doc_pairs (pair TEXT NOT NULL, doc INTEGER NOT NULL, PRIMARY KEY (pair, doc));
        """
    )
    names = {rowid: name for rowid, (name, _) in enumerate(DOCUMENTS, start=1)}
    texts = dict(DOCUMENTS)
    document_pairs = {}
    for rowid, (name, text) in enumerate(DOCUMENTS, start=1):
        connection.execute("INSERT INTO docs (rowid, name, text) VALUES (?, ?, ?)", (rowid, name, text))
        _, a, b = pairs(tokenizer, text)
        document_pairs[name] = a | b
        connection.executemany(
            "INSERT INTO doc_pairs (pair, doc) VALUES (?, ?)", [(pair, rowid) for pair in a | b]
        )

    # The embeddings of the documents, one table of vec0 for each model.
    embedders = []
    for label, model_name, revision, query_prefix, document_prefix in EMBEDDERS:
        model = SentenceTransformer(model_name, revision=revision, device="cpu")
        dimension = model.get_embedding_dimension()
        table = "vec_" + label.replace("-", "_").replace(".", "_")
        connection.execute(
            f"CREATE VIRTUAL TABLE {table} USING vec0(embedding float[{dimension}] distance_metric=cosine)"
        )
        embeddings = model.encode(
            [document_prefix + text for _, text in DOCUMENTS], normalize_embeddings=True
        )
        for rowid, embedding in enumerate(embeddings, start=1):
            connection.execute(
                f"INSERT INTO {table} (rowid, embedding) VALUES (?, ?)",
                (rowid, sqlite_vec.serialize_float32(embedding.tolist())),
            )
        embedders.append((label, model, table, query_prefix))
    reranker = CrossEncoder(RERANKER[0], revision=RERANKER[1], device="cpu")

    print(f"- Embedding models: {', '.join(f'{name} ({revision})' for _, name, revision, _, _ in EMBEDDERS)}")
    print(f"- Reranker: {RERANKER[0]} ({RERANKER[1]})")
    print(f"- Weights of OR + pairs: {WEIGHT_A:g} for a pair A, {WEIGHT_B:g} for a pair B; N = {TOP_N}; k of RRF = {RRF_K}")

    for query_name, query, intent in QUERIES:
        bunsetsu, query_a, query_b = pairs(tokenizer, query)
        or_query = " OR ".join(quoted(text) for text in bunsetsu)

        # The words, and the words and the pairs, of the documents that the words find.
        words = connection.execute(
            "SELECT rowid, -bm25(docs) FROM docs WHERE docs MATCH ? ORDER BY bm25(docs), rowid",
            (or_query,),
        ).fetchall()
        word_scores = {names[rowid]: score for rowid, score in words}
        matched = {
            name: sorted((query_a | query_b) & document_pairs[name]) for name in texts
        }
        with_pairs = {
            name: score
            + WEIGHT_A * len(query_a & document_pairs[name])
            + WEIGHT_B * len(query_b & document_pairs[name])
            for name, score in word_scores.items()
        }
        order = {name: position for position, (name, _) in enumerate(DOCUMENTS)}
        by_words = places(list(word_scores))
        by_pairs_keyword = places(sorted(with_pairs, key=lambda name: (-with_pairs[name], order[name])))

        print()
        print(
            f"**{query_name} {query}**: {intent}. "
            f"Pairs A: {' '.join(sorted(query_a))}; pairs B: {' '.join(sorted(query_b))}"
        )
        for label, model, table, query_prefix in embedders:
            embedding = model.encode([query_prefix + query], normalize_embeddings=True)[0]
            # vec0 takes ORDER BY distance alone; documents at the same distance are put in the
            # order of the example here.
            nearest = sorted(
                connection.execute(
                    f"SELECT rowid, distance FROM {table} WHERE embedding MATCH ? AND k = ? ORDER BY distance",
                    (sqlite_vec.serialize_float32(embedding.tolist()), len(DOCUMENTS)),
                ).fetchall(),
                key=lambda row: (row[1], row[0]),
            )
            distances = {names[rowid]: distance for rowid, distance in nearest}
            by_vector = places([names[rowid] for rowid, _ in nearest])
            rrf = {
                name: 1 / (RRF_K + by_vector[name])
                + (1 / (RRF_K + by_pairs_keyword[name]) if name in by_pairs_keyword else 0.0)
                for name in texts
            }
            by_rrf = places(sorted(texts, key=lambda name: (-rrf[name], by_vector[name])))
            top = [names[rowid] for rowid, _ in nearest[:TOP_N]]
            by_top_pairs = places(sorted(top, key=lambda name: (-len(matched[name]), by_vector[name])))
            scores = dict(zip(top, reranker.predict([(query, texts[name]) for name in top])))
            by_reranker = places(sorted(top, key=lambda name: (-scores[name], by_vector[name])))

            print()
            print(f"{label}:")
            print()
            print(
                f"| Document | Pairs | Words | Words + pairs | Vector | RRF | Top {TOP_N} by pairs | Top {TOP_N}, reranker |"
            )
            print("| --- | --- | --- | --- | --- | --- | --- | --- |")
            for name in sorted(texts, key=lambda name: by_vector[name]):
                found = name in word_scores
                print(
                    "| "
                    + " | ".join(
                        [
                            f"{name} {texts[name]}",
                            " ".join(matched[name]) or "-",
                            f"{by_words[name]} ({word_scores[name]:.2f})" if found else "-",
                            f"{by_pairs_keyword[name]} ({with_pairs[name]:.2f})" if found else "-",
                            f"{by_vector[name]} ({distances[name]:.3f})",
                            f"{by_rrf[name]} ({rrf[name]:.4f})",
                            str(by_top_pairs[name]) if name in by_top_pairs else "-",
                            f"{by_reranker[name]} ({scores[name]:.3f})" if name in by_reranker else "-",
                        ]
                    )
                    + " |"
                )


if __name__ == "__main__":
    main()
