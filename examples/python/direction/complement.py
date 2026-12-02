"""The diagnostic of reversed relations: how the pairs and a vector search complement each other.

    python examples/python/direction/complement.py <scores directory>

For the plain documents and for the paraphrased ones, over the two
realizations of the query together:

- the conditions where the pairs with particles give a tie, and how many of
  them each other method gets right,
- the conditions where each other method is wrong, and how many of them the
  pairs get right,
- the rate of the pairs alone, of each method alone, and of "the pairs, then
  the method on a tie".
"""

import json
import sys
from pathlib import Path

OTHERS = ("e5", "ruri", "reranker")


def outcomes(directory, method, lexical):
    table = {}
    for line in open(Path(directory) / f"{method}.jsonl", encoding="utf-8"):
        row = json.loads(line)
        difference = row["pos"] - row["neg"]
        if lexical and abs(difference) <= 1e-9:
            value = 0
        else:
            value = (difference > 0) - (difference < 0)
        table[(row["group"], row["documents"], row["realization"], row["direction"])] = value
    return table


def main() -> None:
    directory = sys.argv[1]
    pairs = outcomes(directory, "pairs-particle", True)
    others = {method: outcomes(directory, method, False) for method in OTHERS}
    for documents in ("document", "document_paraphrase"):
        keys = [key for key in pairs if key[1] == documents]
        ties = [key for key in keys if pairs[key] == 0]
        wrong = [key for key in keys if pairs[key] == -1]
        right = sum(pairs[key] == 1 for key in keys)
        print(f"--- {documents}: {len(keys)} conditions")
        print(f"pairs: right {right} ({right / len(keys):.3f}), tie {len(ties)}, reversed {len(wrong)}")
        for method, table in others.items():
            alone = sum(table[key] == 1 for key in keys)
            on_ties = sum(table[key] == 1 for key in ties)
            missed = [key for key in keys if table[key] != 1]
            saved = sum(pairs[key] == 1 for key in missed)
            both = sum((pairs[key] if pairs[key] != 0 else table[key]) == 1 for key in keys)
            print(
                f"{method}: alone {alone} ({alone / len(keys):.3f}); "
                f"right on the ties of the pairs {on_ties} of {len(ties)} ({on_ties / max(len(ties), 1):.3f}); "
                f"wrong {len(missed)}, of which the pairs are right {saved} ({saved / max(len(missed), 1):.3f}); "
                f"pairs then {method} {both} ({both / len(keys):.3f})"
            )


main()
