"""The diagnostic of reversed relations in Japanese: where the pairs do not work, what the other ways do.

    python examples/python/direction/where_pairs_fail.py <scores directory>

Two kinds of searches where the dependency pairs do not give the answer:

- the same wording, where the pairs give a tie (they cannot order the two
  documents);
- the other wording (passive and so on), by the pattern of the sentence.

For each, the share of right answers of the two embedding models and of the
reranker, alone.
"""

import json
import sys
from collections import defaultdict
from pathlib import Path

scores = Path(sys.argv[1])


def outcomes(method, lexical):
    table = {}
    for line in open(scores / f"{method}.jsonl", encoding="utf-8"):
        row = json.loads(line)
        difference = row["pos"] - row["neg"]
        value = 0 if lexical and abs(difference) <= 1e-9 else (difference > 0) - (difference < 0)
        table[(row["group"], row["documents"], row["realization"], row["direction"])] = (value, row["pattern"])
    return table


pairs = outcomes("pairs-particle", True)
others = {name: outcomes(name, False) for name in ("e5", "ruri", "reranker")}


def line(label, keys):
    cells = [f"{sum(table[key][0] == 1 for key in keys) / len(keys) * 100:5.1f}%" for table in others.values()]
    reversed_by_pairs = sum(pairs[key][0] == -1 for key in keys)
    print(f"{label:30s} {len(keys):5d}  pairs reversed {reversed_by_pairs:4d}   " + "  ".join(cells))


print(f"{'':30s} {'n':>5s}  {'':19s}   " + "  ".join(f"{name:>6s}" for name in others))
ties = [key for key in pairs if key[1] == "document" and pairs[key][0] == 0]
line("same wording, a tie of the pairs", ties)
other = [key for key in pairs if key[1] == "document_paraphrase"]
line("other wording, all", other)
by_pattern = defaultdict(list)
for key in other:
    by_pattern[pairs[key][1]].append(key)
for pattern, keys in sorted(by_pattern.items(), key=lambda item: -sum(pairs[key][0] == -1 for key in item[1])):
    line("  " + pattern, keys)

# The same, by the kind of relation: the first word of the name of a pattern.
print()
by_relation = defaultdict(list)
for key in other:
    by_relation[pairs[key][1].split("-")[0]].append(key)
for relation, keys in sorted(by_relation.items()):
    line("other wording, " + relation, keys)
