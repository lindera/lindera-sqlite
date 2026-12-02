"""The diagnostic of reversed relations in Japanese: the rates, from the scores.

    python examples/python/direction/report.py <scores directory> [<method>...]

Reads the `<method>.jsonl` files of `score.py` and prints Markdown tables. A
condition is correct when the document that states the direction of the
query scores strictly higher than the document that states the reverse; a
tie is an error, as in SwitchIR (Wu and Zhang, arXiv:2611.15417), whose four
rates these are:

- PairAcc: the two directions of the plain query, averaged.
- FlipBoth: both directions of the plain query are correct.
- ParaAll: per direction, the plain query and its equivalent are both correct.
- ContrastAll: all four conditions of the group are correct.

Choosing at random gives 0.5, 0.25, 0.25 and 0.0625.

Two combinations are computed here from the scores of two methods:

- `A, then B`: A decides; B decides only where A gives a tie.
- `rrf(A, B)`: reciprocal rank fusion of the two rankings of the two
  documents, k = 60; documents that tie in a ranking share its first rank.
"""

import json
import sys
from collections import defaultdict
from pathlib import Path

LEXICAL = ("bm25", "pairs-word", "pairs-particle")
ORDER = ("bm25", "pairs-word", "pairs-particle", "e5", "ruri", "ruri-plain", "reranker")
RELATIONS = ("action", "transfer", "cause", "order", "comparison", "hierarchy")
DOCUMENTS = ("document", "document_paraphrase")
EPSILON = 1e-9


def outcome(pos, neg, lexical):
    """1 correct, 0 tie, -1 the reversed document wins."""
    difference = pos - neg
    if lexical and abs(difference) <= EPSILON:
        return 0
    return (difference > 0) - (difference < 0)


def load(directory, methods):
    """method -> key -> outcome, the key being (group, documents, realization, direction)."""
    table = {}
    relation = {}
    kind = {}
    pattern = {}
    for method in methods:
        rows = [json.loads(line) for line in open(Path(directory) / f"{method}.jsonl", encoding="utf-8")]
        table[method] = {}
        for row in rows:
            key = (row["group"], row["documents"], row["realization"], row["direction"])
            table[method][key] = outcome(row["pos"], row["neg"], method in LEXICAL)
            relation[row["group"]] = row["relation"]
            kind[row["group"]] = row.get("paraphrase", "flipped")
            pattern[row["group"]] = row["pattern"]
    return table, relation, kind, pattern


def then(first, second):
    return {key: value if value != 0 else second[key] for key, value in first.items()}


def rrf(first, second, k=60):
    """Each ranking gives 1/(k+1) to its winner and 1/(k+2) to the other, 1/(k+1) to both on a tie."""
    combined = {}
    for key in first:
        total = first[key] + second[key]
        combined[key] = (total > 0) - (total < 0)
    return combined


def rates(outcomes, groups, documents):
    """The four rates over the groups, for one kind of document."""
    pair = flip = para = contrast = 0.0
    for group in groups:
        correct = {
            (realization, direction): outcomes[(group, documents, realization, direction)] == 1
            for realization in ("query", "query_equivalent")
            for direction in ("ab", "ba")
        }
        anchor = [correct[("query", direction)] for direction in ("ab", "ba")]
        every = [correct[("query", d)] and correct[("query_equivalent", d)] for d in ("ab", "ba")]
        pair += sum(anchor) / 2
        flip += all(anchor)
        para += sum(every) / 2
        contrast += all(every)
    count = len(groups)
    return pair / count, flip / count, para / count, contrast / count


def shares(outcomes, groups, documents, realization):
    """Correct, tie and reversed, over the conditions of one realization of the query."""
    counts = defaultdict(int)
    for group in groups:
        for direction in ("ab", "ba"):
            counts[outcomes[(group, documents, realization, direction)]] += 1
    total = sum(counts.values())
    return counts[1] / total, counts[0] / total, counts[-1] / total


def main() -> None:
    directory = sys.argv[1]
    methods = sys.argv[2:] or [m for m in ORDER if (Path(directory) / f"{m}.jsonl").exists()]
    table, relation, kind, pattern = load(directory, methods)
    groups = sorted(relation)
    for vector in ("e5", "ruri"):
        if vector in table and "pairs-particle" in table:
            table[f"pairs-particle, then {vector}"] = then(table["pairs-particle"], table[vector])
            table[f"rrf(pairs-particle, {vector})"] = rrf(table["pairs-particle"], table[vector])
    names = list(table)

    print(f"groups: {len(groups)}, methods: {len(names)}")
    for documents in DOCUMENTS:
        print(f"\n## {documents}: the four rates, all relations\n")
        print("| method | PairAcc | FlipBoth | ParaAll | ContrastAll |")
        print("| --- | --- | --- | --- | --- |")
        print("| (random) | 0.500 | 0.250 | 0.250 | 0.063 |")
        for name in names:
            print(f"| {name} | " + " | ".join(f"{value:.3f}" for value in rates(table[name], groups, documents)) + " |")

    for documents in DOCUMENTS:
        print(f"\n## {documents}: correct / tie / reversed, by the realization of the query\n")
        print("| method | query | query_equivalent |")
        print("| --- | --- | --- |")
        for name in names:
            cells = [
                " / ".join(f"{value:.3f}" for value in shares(table[name], groups, documents, realization))
                for realization in ("query", "query_equivalent")
            ]
            print(f"| {name} | " + " | ".join(cells) + " |")

    for documents in DOCUMENTS:
        print(f"\n## {documents}: ContrastAll by relation\n")
        print("| method | " + " | ".join(RELATIONS) + " |")
        print("| --- |" + " --- |" * len(RELATIONS))
        for name in names:
            cells = []
            for one in RELATIONS:
                members = [group for group in groups if relation[group] == one]
                cells.append(f"{rates(table[name], members, documents)[3]:.3f}")
            print(f"| {name} | " + " | ".join(cells) + " |")

    print("\n## document_paraphrase: correct, by the order of the two entities in the paraphrase\n")
    orders = [one for one in ("same", "flipped") if any(kind[group] == one for group in groups)]
    counts = {one: sum(kind[group] == one for group in groups) for one in orders}
    print("| method | " + " | ".join(f"{one} ({counts[one]}): query | {one}: query_equivalent" for one in orders) + " |")
    print("| --- |" + " --- | --- |" * len(orders))
    for name in names:
        cells = []
        for one in orders:
            members = [group for group in groups if kind[group] == one]
            for realization in ("query", "query_equivalent"):
                cells.append(f"{shares(table[name], members, 'document_paraphrase', realization)[0]:.3f}")
        print(f"| {name} | " + " | ".join(cells) + " |")

    shown = [name for name in names if "rrf(" not in name and ", then" not in name and name not in ("bm25", "pairs-word")]
    for documents in DOCUMENTS:
        print(f"\n## {documents}: correct (query / query_equivalent), by pattern\n")
        print("| pattern | groups | " + " | ".join(shown) + " |")
        print("| --- | --- |" + " --- |" * len(shown))
        seen = []
        for group in groups:
            if pattern[group] not in seen:
                seen.append(pattern[group])
        for one in sorted(seen):
            members = [group for group in groups if pattern[group] == one]
            cells = [
                " / ".join(f"{shares(table[name], members, documents, r)[0]:.2f}" for r in ("query", "query_equivalent"))
                for name in shown
            ]
            print(f"| {one} | {len(members)} | " + " | ".join(cells) + " |")


main()
