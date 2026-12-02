"""The diagnostic of reversed relations in Japanese: what the pairs add, over every search, and where they are wrong.

    python examples/python/direction/overall.py <scores directory>

For each way to search, alone and with the pairs deciding first: the share of
right answers on the same wording (1,200 searches), on the other wording
(1,200 searches) and on all of them (2,400 searches). Then, for the searches
of the other wording, how the pairs answer for each pattern of sentence: how
often they choose the reversed document, which is what lowers a combination.
"""

import json
import sys
from collections import Counter, defaultdict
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


particle = outcomes("pairs-particle", True)


def then(other):
    return {key: (value if value != 0 else other[key][0], pattern) for key, (value, pattern) in particle.items()}


def share(table, keep):
    values = [value for key, (value, _) in table.items() if keep(key)]
    return sum(value == 1 for value in values), len(values)


same = lambda key: key[1] == "document"
other = lambda key: key[1] == "document_paraphrase"
every = lambda key: True

print(f"{'way':34s} {'same wording':>18s} {'other wording':>18s} {'all':>18s}")
for name, lexical in [("bm25", True), ("e5", False), ("ruri", False), ("ruri-plain", False), ("reranker", False)]:
    alone = outcomes(name, lexical)
    for label, table in [(name, alone), (f"pairs, then {name}", then(alone))]:
        cells = []
        for keep in (same, other, every):
            right, total = share(table, keep)
            cells.append(f"{right:5d}/{total} {right / total * 100:5.1f}%")
        print(f"{label:34s} " + " ".join(f"{cell:>18s}" for cell in cells))
right, total = share(particle, every)
print(f"{'pairs alone':34s} " + " ".join(f"{r:5d}/{t} {r / t * 100:5.1f}%" .rjust(18) for r, t in (share(particle, same), share(particle, other), (right, total))))

print()
print("the pairs on the other wording, by pattern: right / tie / reversed")
by_pattern = defaultdict(Counter)
for key, (value, pattern) in particle.items():
    if other(key):
        by_pattern[pattern][value] += 1
reversed_total = sum(counter[-1] for counter in by_pattern.values())
for pattern, counter in sorted(by_pattern.items(), key=lambda item: -item[1][-1]):
    if counter[-1] or counter[1]:
        print(f"  {pattern:28s} right {counter[1]:4d}  tie {counter[0]:4d}  reversed {counter[-1]:4d}")
print(f"  reversed in all: {reversed_total}; patterns with a reversed answer: {sum(1 for c in by_pattern.values() if c[-1])} of {len(by_pattern)}")
