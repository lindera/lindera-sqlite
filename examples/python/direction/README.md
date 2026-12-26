# Check the direction of a relation

The scripts of [`examples/python/direction/`](./) check one thing on more sentences than the 20 documents of [Compare with vector search](../README.md): whether a way to search tells apart two documents that differ in the direction of a relation alone, who does what to whom. [`groups.jsonl`](groups.jsonl) has 300 groups of sentences, 50 for each of six kinds of relation: an action, a transfer, a cause, an order in time, a comparison and a hierarchy. A group has two entities and four sentences, each in the two directions. The first group, `action-01`:

| Sentence | One direction | The reverse |
| --- | --- | --- |
| Query | 犬が猫を追いかけた | 猫が犬を追いかけた |
| Query in another word order | 猫を犬が追いかけた | 犬を猫が追いかけた |
| Document in the wording of the query | 昨日、公園で犬が猫を追いかけた。 | 昨日、公園で猫が犬を追いかけた。 |
| Document in another wording | 昨日、公園で猫が犬に追いかけられた。 | 昨日、公園で犬が猫に追いかけられた。 |

A search is a query against the two documents of one wording: 300 groups, two queries, two directions and two wordings give 2,400 searches. A way is right when it scores the document of the direction of the query above the document of the reverse, and a tie is wrong. Choosing at random is right half of the time. The idea is that of SwitchIR (Zhanyu Wu and Richong Zhang, [When Direction Matters: Diagnosing Relational Instruction Following in Dense Retrieval](https://arxiv.org/abs/2611.15417)), with a plain sentence as the query instead of an instruction. This is not a reproduction of the paper.

[`score.py`](score.py) scores the searches by one of seven ways:

| Way | Score |
| --- | --- |
| `bm25` | Okapi BM25 on the words of Lindera with IPADIC, with k1 = 1.2 and b = 0.75 |
| `pairs-word` | The number of dependency pairs that the query and the document share, in the form `word` of the token filter `japanese_dependency_pair`, such as `犬>追いかける` |
| `pairs-particle` | The same in its form `word_particle`, such as `犬/が>追いかける` |
| `e5` | The cosine similarity of the embeddings of [intfloat/multilingual-e5-base](https://huggingface.co/intfloat/multilingual-e5-base), with the prefixes of its card |
| `ruri` | The same with [cl-nagoya/ruri-v3-310m](https://huggingface.co/cl-nagoya/ruri-v3-310m) and its prefixes for a search |
| `ruri-plain` | The same model without a prefix |
| `reranker` | The score of the cross-encoder [cl-nagoya/ruri-v3-reranker-310m](https://huggingface.co/cl-nagoya/ruri-v3-reranker-310m) |

The scripts do not load the extension: they make the words and the pairs with the Python package of Lindera, and compute BM25 themselves. The two documents of a search have the same words and the same length, so the words give a tie, whatever computes BM25. CI does not run the scripts. With the virtual environment, the dictionary and the model of [Compare with vector search](../README.md), which `make configure` and `make dictionary` make, from the root of the repository:

```shell
for method in bm25 pairs-word pairs-particle; do .venv/bin/python examples/python/direction/score.py $method examples/python/direction/groups.jsonl direction-scores .tmp/dictionaries/7.4.3/lindera-ipadic .tmp/dictionaries/7.4.3/lindera-dependency-ipadic/dependency.model; done
for method in e5 ruri ruri-plain reranker; do .venv/bin/python examples/python/direction/score.py $method examples/python/direction/groups.jsonl direction-scores; done
.venv/bin/python examples/python/direction/overall.py direction-scores
```

The models are those of `compare.py`, at the same revisions. The last command prints, for each way alone and with the pairs first (`pairs-particle` decides, and the way decides where the pairs give a tie), how many searches are right with the documents in the wording of the query, with the documents in another wording, and in all:

<!-- the output of overall -->

```text
way                                      same wording      other wording                all
bm25                                    0/1200   0.0%      0/1200   0.0%      0/2400   0.0%
pairs, then bm25                     1118/1200  93.2%     44/1200   3.7%   1162/2400  48.4%
e5                                    862/1200  71.8%    455/1200  37.9%   1317/2400  54.9%
pairs, then e5                       1174/1200  97.8%    407/1200  33.9%   1581/2400  65.9%
ruri                                  858/1200  71.5%    619/1200  51.6%   1477/2400  61.5%
pairs, then ruri                     1172/1200  97.7%    532/1200  44.3%   1704/2400  71.0%
ruri-plain                           1057/1200  88.1%    578/1200  48.2%   1635/2400  68.1%
pairs, then ruri-plain               1189/1200  99.1%    474/1200  39.5%   1663/2400  69.3%
reranker                             1036/1200  86.3%    879/1200  73.2%   1915/2400  79.8%
pairs, then reranker                 1199/1200  99.9%    706/1200  58.8%   1905/2400  79.4%
pairs alone                          1118/1200  93.2%     44/1200   3.7%   1162/2400  48.4%

the pairs on the other wording, by pattern: right / tie / reversed
  action                       right    0  tie    1  reversed   67
  action-causative             right    0  tie    0  reversed   44
  order-sakini                 right    0  tie    0  reversed   44
  cause-genin-de               right    0  tie   22  reversed   22
  order-tsuzuite               right    0  tie   22  reversed   22
  order-ato                    right    0  tie   18  reversed   18
  order-tsugi                  right    0  tie   16  reversed   16
  action-long                  right    0  tie   28  reversed   16
  transfer                     right    0  tie   60  reversed    8
  transfer-hakobu              right   44  tie    0  reversed    0
  reversed in all: 257; patterns with a reversed answer: 9 of 31
```

<!-- end of the output of overall -->

How to read it:

- The words alone are never right: every search is a tie.
- In the wording of the query, the pairs with a particle are right in 1,118 of the 1,200 searches and never choose the reverse. The other 82 are ties, in three patterns of sentences. Deciding first, they bring the vector search from 72% to 98%, and the reranker from 86% to 99.9%.
- In another wording, the pairs are right in 44 searches, give a tie in 899, and choose the reverse in 257: in the passive, the document of the reverse, 犬が猫に追いかけられた, has the pair `犬/が>追いかける` of the query 犬が猫を追いかけた. There, deciding first, they lower the vector search and the reranker, which alone is right in 73%.

[`report.py`](report.py) prints the four rates of SwitchIR for each way, also by relation and by pattern, and `complement.py`, `where_pairs_fail.py` and `pairs_rescue.py` count where the pairs and the other ways fail or help each other. Each takes the directory of the scores, as `overall.py` does. [`build.py`](build.py) makes `groups.jsonl` again from the patterns of `relations.py` and `patterns_more.py`, and checks with the dictionary that each entity is one word, and that the two directions of a sentence have the same words:

```shell
.venv/bin/python examples/python/direction/build.py .tmp/dictionaries/7.4.3/lindera-ipadic .tmp/dictionaries/7.4.3/lindera-dependency-ipadic/dependency.model groups.jsonl
cmp groups.jsonl examples/python/direction/groups.jsonl
```

What the check does not measure:

- The sentences are made by the author from patterns. No query of a user is among them.
- A way chooses between two documents. Nothing is ranked among many documents, as [Measuring the Weights](https://lindera.github.io/lindera-sqlite/guide/measuring_weights.html) does.
- Documents that differ in the direction alone favor the dependency pairs: nothing else tells them apart.
