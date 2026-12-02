"""The diagnostic of reversed relations in Japanese: the searches the other ways get wrong, and the pairs on them.

    python examples/python/direction/pairs_rescue.py <scores directory>

For the vector search (two embedding models) and the reranker, on the same
wording and on the other wording: how many searches the way gets wrong, and
on how many of those the dependency pairs choose the right document, give a
tie, or choose the reversed one.
"""

import json
import sys
from pathlib import Path

scores = Path(sys.argv[1])


def outcomes(method, lexical):
    table = {}
    for line in open(scores / f"{method}.jsonl", encoding="utf-8"):
        row = json.loads(line)
        difference = row["pos"] - row["neg"]
        value = 0 if lexical and abs(difference) <= 1e-9 else (difference > 0) - (difference < 0)
        table[(row["group"], row["documents"], row["realization"], row["direction"])] = value
    return table


pairs = outcomes("pairs-particle", True)
for documents, label in (("document", "same wording"), ("document_paraphrase", "other wording")):
    keys = [key for key in pairs if key[1] == documents]
    print(f"{label}: {len(keys)} searches")
    for name in ("e5", "ruri", "reranker"):
        table = outcomes(name, False)
        wrong = [key for key in keys if table[key] != 1]
        right = sum(pairs[key] == 1 for key in wrong)
        tie = sum(pairs[key] == 0 for key in wrong)
        reversed_ = sum(pairs[key] == -1 for key in wrong)
        print(
            f"  {name:9s} wrong in {len(wrong):4d} ({len(wrong) / len(keys) * 100:4.1f}%); on those, the pairs: "
            f"right {right:4d} ({right / len(wrong) * 100:5.1f}%), tie {tie:4d}, reversed {reversed_:4d}"
        )
