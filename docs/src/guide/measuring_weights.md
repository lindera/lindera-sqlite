# Measuring the Weights

The weights of the way OR + pairs of [the example](https://github.com/lindera/lindera-sqlite/blob/main/examples/rust/README.md), 1 for a pair A, of the form `頭痛>治す`, and 0.05 for a pair B, of the form `頭痛/を>治す` with the particle, are measured on [JQaRA](https://huggingface.co/datasets/hotchpotch/JQaRA), a set of Japanese quiz questions, each with candidate passages of Wikipedia judged relevant when they have the answer, as lindera-tantivy measures its own ([its section "Measuring the weights"](https://github.com/lindera/lindera-tantivy#measuring-the-weights)). The questions of JQaRA come from [JAQKET](https://sites.google.com/view/project-aio/dataset) (CC BY-SA 4.0), and its passages from Wikipedia (CC BY-SA 4.0 or GFDL), so it is downloaded to run the measurement, and is not in this repository. The program in [`eval/`](https://github.com/lindera/lindera-sqlite/blob/main/eval/src/main.rs), a Cargo project of its own that CI neither builds nor runs, measures them:

- As the evaluator of JQaRA does, it ranks the candidates of each question among themselves, each as its title and its text, in FTS5 tables of their own, with IPADIC: 1,667 questions with 100 candidates each in the split test, and 1,737 with 50 in the split dev.
- The words and the pairs are those of the example, made by the same code, the module `pairs` of the package of the examples, `examples/rust`: an OR of the bunsetsu of the question, scored by `-bm25()` with the configuration of the example, and the pairs A and B of the question that a candidate has. A candidate that the OR does not find ranks last, as the example does not find it. Candidates of the same score are in the order of a hash of their ID: JQaRA lists the relevant ones near the top.
- It compares four ways: the words alone; the words plus a constant for each pair, as the example; the words plus the BM25 of the pairs times a weight, from FTS5 tables of the pairs; and the words times 1 plus a weight for each pair.
- For each way, the weights for the pairs A and B with the best nDCG@10 on dev, each among six values, or eight for the constants, are measured on test. p is that of a paired randomization test of the nDCG@10 of each question against the words alone, with 10,000 rounds.
- The bunsetsu and the pairs come from the analysis of the dependencies of Lindera, so the numbers change with its version: the tables are those of Lindera 7.4.3. With 7.2.0, six of their rows differed. A half-width mark at the end of a question, such as the `?` of 何という?, was a bunsetsu of its own then, and the OR of the words found every candidate with it. Lindera 7.3.0 reads such a mark as the end of the bunsetsu before it ([its release notes](https://github.com/lindera/lindera/releases/tag/v7.3.0)).

| Way | Weights | nDCG@10 on dev | nDCG@10 on test | MRR@10 on test | p against the words alone |
| --- | --- | --- | --- | --- | --- |
| Words alone | - | 0.6879 | 0.4442 | 0.6870 | - |
| Words + constant per pair | A 1, B 0.05 | 0.6924 | 0.4489 | 0.7002 | 0.0036 |
| Words + weight × BM25 of the pairs | A 0.25, B 0 | 0.6915 | 0.4451 | 0.6918 | 0.5224 |
| Words × (1 + weight per pair) | A 0.25, B 0 | 0.6917 | 0.4491 | 0.7011 | 0.0024 |
| Words + constant per pair, the former weights of the example | A 1, B 2 | - | 0.4402 | 0.6958 | 0.1258 |

A constant for each pair, the simplest of the ways, raises nDCG@10 on test by 0.0047 over the words alone, and the words times 1 plus a weight for each pair do about as well. The pairs A do it: the pairs B add 0.05 to their pairs A with the constants, and nothing in the other ways. The former weights of the example, 1 and 2, lowered nDCG@10 by 0.0040, which the test does not tell from chance. With Tantivy, lindera-tantivy measures 0.25 for a pair A and 0.5 for a pair B: the engines score the words differently. The candidates of a question of JQaRA are on its subject, and FTS5 floors the IDF of a word that half of them or more have: of the candidates that the words find, 21% on dev and 25% on test score below 0.001 by the words, and among those, only the pairs raise one above another. The words alone give 0.4442, where lindera-tantivy measures 0.4848 with Tantivy. The relevant passages of JQaRA are those with the answer of a question, not those that state the relations of the question, so these numbers tell how much the pairs help to find the answers of quiz questions.

The program also measures the statement of [Index the pairs](dependency_pairs.md#index-the-pairs), with its three tables and their configurations, all with `query any`, and the question whole as its string. A candidate that the table of the words does not find ranks last, as the statement keeps the documents of that table alone. The weights of the pairs and of the pairs with a particle each try the six values of the BM25 of the pairs above:

| Way | Weights | nDCG@10 on dev | nDCG@10 on test | MRR@10 on test | p against the words alone |
| --- | --- | --- | --- | --- | --- |
| Words alone, `query any` | - | 0.6018 | 0.2776 | 0.4534 | - |
| Words + weights × BM25 of the pairs, `query any` | pairs 0, with a particle 0 | 0.6018 | 0.2776 | 0.4534 | 1.0000 |
| Words + weights × BM25 of the pairs, `query any`, the former weights of the section | pairs 1, with a particle 2 | - | 0.2805 | 0.4428 | 0.5777 |

The statement ranks the candidates of JQaRA poorly, and the pairs do not help it: the weights best on dev are 0 for both, and those of the section, 1 and 2, raise nDCG@10 on test by 0.0029 alone, which the test does not tell from chance. With `query any`, the IDF of the words is that of the candidates with any word of the question, and nearly every candidate of a question has one: of the candidates that the words of the section find, 99.6% on dev and 99.9% on test score below 0.001 by the words. Its words alone give 0.2776, where the OR of the bunsetsu of the example gives 0.4442. The section keeps its weights, which order the documents of the example, whose groups are on different subjects; to rank documents on one subject, the example does better.

Run it from the root of the repository with the two files of JQaRA, and the extension built with IPADIC and its model of dependencies, which the tables of the pairs of the section need. It takes about a minute on a machine with 32 cores, once built:

```shell
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/dev-00000-of-00001.parquet
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/test-00000-of-00001.parquet
make build FEATURES=embed-ipadic,embed-dependency-ipadic
LINDERA_SQLITE_LIB_DIR=$PWD/target/release cargo run --release --manifest-path eval/Cargo.toml -- dev-00000-of-00001.parquet test-00000-of-00001.parquet
```

`make test-features` ([Testing](../development/testing.md)) runs the tests of the program, without the files of JQaRA. One of them computes the features of the documents of the example for its first query, and checks them against the outputs of the example and of [Index the pairs](dependency_pairs.md#index-the-pairs).
