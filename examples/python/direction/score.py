"""The diagnostic of reversed relations in Japanese: the scores of one method.

    python examples/python/direction/score.py <method> <groups.jsonl> <out directory> [<dictionary> <model>]

Writes `<out directory>/<method>.jsonl`, one line per condition: a query (one
of two realizations, one of two directions) against the document that states
its direction (`pos`) and the document that states the reverse (`neg`), for
the plain documents and for the paraphrased ones. `report.py` turns the lines
into rates.

Methods:

- `bm25`: Okapi BM25 over the words of Lindera (IPADIC), k1 = 1.2 and
  b = 0.75 as in SQLite FTS5, document frequencies over all the documents of
  the file. Needs the dictionary.
- `pairs-word`, `pairs-particle`: the number of dependency pairs the query
  and the document share, in the two forms of `japanese_dependency_pair`.
  Needs the dictionary and the model.
- `e5`: cosine of `intfloat/multilingual-e5-base`, with its `query: ` and
  `passage: ` prefixes.
- `ruri`: cosine of `cl-nagoya/ruri-v3-310m`, with the prefixes its model
  card gives for a query and for a document of a search.
- `ruri-plain`: the same model without a prefix, which its card gives for
  the meaning of a sentence.
- `reranker`: the score of the cross-encoder `cl-nagoya/ruri-v3-reranker-310m`.

The models come from Hugging Face without a token, at the revisions named
below; the revision is printed and written to
`<out directory>/<method>.meta.json`.
"""

import json
import math
import os
import sys
from collections import Counter
from pathlib import Path

os.environ.setdefault("HF_HUB_DISABLE_IMPLICIT_TOKEN", "1")
os.environ.setdefault("HF_HUB_DISABLE_TELEMETRY", "1")
os.environ.setdefault("TOKENIZERS_PARALLELISM", "false")

QUERIES = ("query", "query_equivalent")
DOCUMENTS = ("document", "document_paraphrase")
DIRECTIONS = ("ab", "ba")
# The models and their revisions on the Hugging Face Hub, those of `examples/python/compare.py`.
E5 = ("intfloat/multilingual-e5-base", "d128750597153bb5987e10b1c3493a34e5a4502a")
RURI = ("cl-nagoya/ruri-v3-310m", "18b60fb8c2b9df296fb4212bb7d23ef94e579cd3")
RERANKER = ("cl-nagoya/ruri-v3-reranker-310m", "bb46934ee9ed09f850b9fcff17501b3ef7ddb2b3")
MODELS = {"e5": E5, "ruri": RURI, "ruri-plain": RURI, "reranker": RERANKER}
# The prefixes the model cards ask for. Ruri v3 has no prompt in its
# configuration: its card gives one prefix for queries, one for documents,
# and the empty one for the meaning of a sentence (`ruri-plain`).
PROMPTS = {
    "e5": {"query": "query: ", "document": "passage: "},
    "ruri": {"query": "検索クエリ: ", "document": "検索文書: "},
    "ruri-plain": {"query": "", "document": ""},
}


def conditions(groups):
    """Every (group, documents, query realization, direction) with its three texts."""
    for group in groups:
        for documents in DOCUMENTS:
            for realization in QUERIES:
                for direction in DIRECTIONS:
                    other = "ba" if direction == "ab" else "ab"
                    yield {
                        "group": group["id"],
                        "relation": group["relation"],
                        "pattern": group["pattern"],
                        "paraphrase": group.get("paraphrase", "flipped"),
                        "documents": documents,
                        "realization": realization,
                        "direction": direction,
                        "query": group[realization][direction],
                        "pos_text": group[documents][direction],
                        "neg_text": group[documents][other],
                    }


def lexical_scorer(method, groups, dictionary, model):
    from lindera import TokenizerBuilder

    builder = TokenizerBuilder().set_dictionary(dictionary)
    if method != "bm25":
        form = "word" if method == "pairs-word" else "word_particle"
        builder = builder.append_token_filter("japanese_dependency", {"model": model})
        builder = builder.append_token_filter("japanese_dependency_pair", {"form": form})
    tokenizer = builder.build()
    cache = {}

    def terms(text):
        if text not in cache:
            cache[text] = [token.surface for token in tokenizer.tokenize(text)]
        return cache[text]

    if method != "bm25":
        return lambda query, document: float(len(set(terms(query)) & set(terms(document)))), {}

    corpus = sorted({group[documents][d] for group in groups for documents in DOCUMENTS for d in DIRECTIONS})
    frequency = Counter(term for text in corpus for term in set(terms(text)))
    average = sum(len(terms(text)) for text in corpus) / len(corpus)
    k1, b = 1.2, 0.75

    def bm25(query, document):
        counts = Counter(terms(document))
        length = len(terms(document))
        score = 0.0
        for term in sorted(set(terms(query))):
            count = counts.get(term, 0)
            if count == 0:
                continue
            idf = math.log((len(corpus) - frequency[term] + 0.5) / (frequency[term] + 0.5) + 1.0)
            score += idf * count * (k1 + 1) / (count + k1 * (1 - b + b * length / average))
        return score

    return bm25, {"documents": len(corpus), "k1": k1, "b": b}


def snapshot(repository, revision):
    """The directory of the files of a model at a revision, which it downloads once."""
    from huggingface_hub import snapshot_download

    return snapshot_download(repository, revision=revision, token=False)


def embedding_scorer(method, rows):
    from sentence_transformers import SentenceTransformer

    repository, revision = MODELS[method]
    model = SentenceTransformer(snapshot(repository, revision), device="cpu")
    prompts = PROMPTS[method]
    queries = sorted({row["query"] for row in rows})
    documents = sorted({text for row in rows for text in (row["pos_text"], row["neg_text"])})
    vectors = {}
    for role, texts in (("query", queries), ("document", documents)):
        encoded = model.encode(
            [prompts[role] + text for text in texts], normalize_embeddings=True, batch_size=32, show_progress_bar=False
        )
        vectors[role] = dict(zip(texts, encoded, strict=True))
    meta = {"model": repository, "revision": revision, "prompts": prompts, "dimension": len(encoded[0])}
    return lambda query, document: float(vectors["query"][query] @ vectors["document"][document]), meta


def reranker_scorer(method, rows):
    from sentence_transformers import CrossEncoder

    repository, revision = MODELS[method]
    model = CrossEncoder(snapshot(repository, revision), device="cpu")
    wanted = sorted({(row["query"], text) for row in rows for text in (row["pos_text"], row["neg_text"])})
    scores = model.predict(wanted, batch_size=32, show_progress_bar=False)
    table = {pair: float(score) for pair, score in zip(wanted, scores, strict=True)}
    return lambda query, document: table[(query, document)], {
        "model": repository, "revision": revision, "pairs": len(wanted)
    }


def main() -> None:
    method, groups_path, out = sys.argv[1:4]
    groups = [json.loads(line) for line in open(groups_path, encoding="utf-8")]
    rows = list(conditions(groups))
    if method in ("bm25", "pairs-word", "pairs-particle"):
        score, meta = lexical_scorer(method, groups, *sys.argv[4:6])
    elif method in PROMPTS:
        score, meta = embedding_scorer(method, rows)
    elif method == "reranker":
        score, meta = reranker_scorer(method, rows)
    else:
        raise SystemExit(f"unknown method: {method}")

    Path(out).mkdir(parents=True, exist_ok=True)
    with open(Path(out) / f"{method}.jsonl", "w", encoding="utf-8") as file:
        for row in rows:
            row = dict(row, method=method, pos=score(row["query"], row["pos_text"]), neg=score(row["query"], row["neg_text"]))
            file.write(json.dumps(row, ensure_ascii=False) + "\n")
    meta = dict(meta, method=method, groups=len(groups), conditions=len(rows))
    with open(Path(out) / f"{method}.meta.json", "w", encoding="utf-8") as file:
        json.dump(meta, file, ensure_ascii=False, indent=2)
    print(json.dumps(meta, ensure_ascii=False))


main()
