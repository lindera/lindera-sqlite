"""The diagnostic of reversed relations in Japanese: the groups, from the patterns.

    python examples/python/direction/build.py <dictionary> <model> <groups.jsonl>

Writes one group per line and checks each one with Lindera:

- the two entities are one word of the dictionary each, in the query,
- the two directions of the query, of its equivalent and of the document
  have the same words (so that a search by words cannot tell them apart),
- the dependency pairs with particles of the two directions of the query
  differ.

A group that fails one of the first two checks is written all the same and
reported as a problem of the data. A group whose pairs do not differ is a
note, not a problem: its sentences are fine, and the pairs cannot tell its
two directions apart, which is a result to report. The checks do not look at
the paraphrased document, whose words differ by design.
"""

import json
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from lindera import TokenizerBuilder  # noqa: E402

from relations import PATTERNS  # noqa: E402

TEMPLATES = ("query", "query_equivalent", "document", "document_paraphrase")


def groups():
    """The groups of all the patterns, numbered within their relation."""
    counts = Counter()
    for pattern in PATTERNS:
        for item in pattern["items"]:
            fields = dict(zip(pattern["fields"], item, strict=True))
            reversed_fields = dict(fields, a=fields["b"], b=fields["a"])
            counts[pattern["relation"]] += 1
            group = {
                "id": f"{pattern['relation']}-{counts[pattern['relation']]:02}",
                "relation": pattern["relation"],
                "pattern": pattern["name"],
                "a": fields["a"],
                "b": fields["b"],
                "paraphrase": pattern.get("paraphrase", "flipped"),
            }
            for template in TEMPLATES:
                group[template] = {
                    "ab": pattern[template].format(**fields),
                    "ba": pattern[template].format(**reversed_fields),
                }
            yield group


def main() -> None:
    dictionary, model, out = sys.argv[1:4]
    words = TokenizerBuilder().set_dictionary(dictionary).build()
    pairs = (
        TokenizerBuilder()
        .set_dictionary(dictionary)
        .append_token_filter("japanese_dependency", {"model": model})
        .append_token_filter("japanese_dependency_pair", {"form": "word_particle"})
        .build()
    )

    def surfaces(text):
        return [token.surface for token in words.tokenize(text)]

    def pair_set(text):
        return {token.surface for token in pairs.tokenize(text)}

    problems = []
    notes = []
    per_relation = Counter()
    seen = set()
    with open(out, "w", encoding="utf-8") as file:
        for group in groups():
            per_relation[group["relation"]] += 1
            query = surfaces(group["query"]["ab"])
            for entity in (group["a"], group["b"]):
                if entity not in query:
                    problems.append((group["id"], f"{entity} is not one word: {' '.join(query)}"))
            for template in ("query", "query_equivalent", "document"):
                ab, ba = (Counter(surfaces(group[template][d])) for d in ("ab", "ba"))
                if ab != ba:
                    problems.append((group["id"], f"{template}: the two directions differ in words"))
            if pair_set(group["query"]["ab"]) == pair_set(group["query"]["ba"]):
                notes.append((group["id"], group["pattern"]))
            key = (group["pattern"], frozenset((group["a"], group["b"])))
            if key in seen:
                problems.append((group["id"], "the same entities twice in a pattern"))
            seen.add(key)
            file.write(json.dumps(group, ensure_ascii=False) + "\n")

    for relation, count in per_relation.items():
        print(f"{relation}: {count} groups")
    print(f"total: {sum(per_relation.values())} groups, {len(problems)} problems")
    by_pattern = Counter(pattern for _, pattern in notes)
    for pattern, count in by_pattern.items():
        print(f"NOTE {pattern}: the pairs of the two directions of the query are the same in {count} groups")
    for group_id, problem in problems:
        print(f"PROBLEM {group_id}: {problem}")


main()
