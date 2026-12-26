# 重みの計測

[例](https://github.com/lindera/lindera-sqlite/blob/main/examples/rust/README.md)の方法 OR + pairs の重み（`頭痛>治す` の形のペア A に 1、助詞の付いた `頭痛/を>治す` の形のペア B に 0.05）は、lindera-tantivy が自分の重みを計測したのと同じく（[その節「Measuring the weights」](https://github.com/lindera/lindera-tantivy#measuring-the-weights)）、[JQaRA](https://huggingface.co/datasets/hotchpotch/JQaRA) で計測したものです。JQaRA は日本語のクイズの問題のデータセットで、問題ごとに Wikipedia の候補の文章があり、答えを含む文章が関連ありと判定されています。JQaRA の問題は [JAQKET](https://sites.google.com/view/project-aio/dataset)（CC BY-SA 4.0）から、文章は Wikipedia（CC BY-SA 4.0 または GFDL）から取られているので、計測するときにダウンロードし、このリポジトリには入れていません。計測は [`eval/`](https://github.com/lindera/lindera-sqlite/blob/main/eval/src/main.rs) のプログラムが行います。これは独立した Cargo のプロジェクトで、CI はビルドも実行もしません。

- JQaRA の評価と同じく、問題ごとにその候補の中で順位を付けます。各候補はタイトルと本文で、候補ごとの FTS5 の表に IPADIC で入れます。split test は 1,667 問で各 100 候補、split dev は 1,737 問で各 50 候補です。
- 単語とペアは例と同じもので、同じコード（例のパッケージ `examples/rust` のモジュール `pairs`）で作ります。問題の文節の OR を例の設定で `-bm25()` で採点し、候補が持つ問題のペア A と B を数えます。OR が見つけない候補は、例が見つけないのと同じく最下位にします。同じ値の候補は ID のハッシュの順に並べます。JQaRA は関連ありの候補を上の方に並べているためです。
- 4 つの方法を比べます。単語だけ、例と同じく単語にペアごとの定数を足すもの、単語にペアの FTS5 の表の BM25 の重み倍を足すもの、単語にペアごとの重みを足した 1 を掛けるものです。
- 各方法で、dev での nDCG@10 が最もよいペア A と B の重みを、それぞれ 6 つの値（定数では 8 つ）から選び、test で計測します。p は、問題ごとの nDCG@10 を単語だけと比べる、対応のあるランダム化検定の値で、10,000 回です。
- 文節とペアは Lindera の係り受け解析から作るので、数値は Lindera の版で変わります。表は Lindera 7.4.3 のものです。7.2.0 では 6 行が違いました。「何という?」の `?` のような問題の末尾の半角の記号が、当時は 1 つの文節になり、単語の OR がその記号を持つ候補をすべて見つけていました。Lindera 7.3.0 は、こうした記号を前の文節の終わりとして読みます（[そのリリースノート](https://github.com/lindera/lindera/releases/tag/v7.3.0)）。

| 方法 | 重み | dev の nDCG@10 | test の nDCG@10 | test の MRR@10 | 単語だけに対する p |
| --- | --- | --- | --- | --- | --- |
| 単語だけ | - | 0.6879 | 0.4442 | 0.6870 | - |
| 単語 + ペアごとの定数 | A 1、B 0.05 | 0.6924 | 0.4489 | 0.7002 | 0.0036 |
| 単語 + 重み × ペアの BM25 | A 0.25、B 0 | 0.6915 | 0.4451 | 0.6918 | 0.5224 |
| 単語 × (1 + ペアごとの重み) | A 0.25、B 0 | 0.6917 | 0.4491 | 0.7011 | 0.0024 |
| 単語 + ペアごとの定数、例の前の重み | A 1、B 2 | - | 0.4402 | 0.6958 | 0.1258 |

最も単純な、ペアごとの定数を足す方法は、test の nDCG@10 を単語だけより 0.0047 上げ、単語にペアごとの重みを足した 1 を掛ける方法もほぼ同じです。効いているのはペア A です。ペア B は、定数ではペア A に 0.05 を足し、ほかの方法では何も足しません。例の前の重み 1 と 2 は nDCG@10 を 0.0040 下げましたが、検定では偶然と区別できません。lindera-tantivy は Tantivy でペア A に 0.25、ペア B に 0.5 を計測しています。単語の採点がエンジンによって違うためです。JQaRA の問題の候補はその話題についてのもので、FTS5 は候補の半分以上が持つ単語の IDF を下限に抑えます。単語が見つける候補のうち、dev で 21%、test で 25% は単語の値が 0.001 未満で、それらの間ではペアだけが順位を分けます。単語だけでは 0.4442 で、lindera-tantivy は Tantivy で 0.4848 を計測しています。JQaRA の関連ありの文章は、問題の関係を述べる文章ではなく答えを含む文章なので、これらの数値は、クイズの問題の答えを見つけるのにペアがどれだけ役立つかを示します。

プログラムは、[ペアの索引](dependency_pairs.md#ペアの索引)の文も、その 3 つの表と設定で、すべて `query any` にし、問題全体を文字列にして計測します。単語の表が見つけない候補は、文がその表の文書だけを残すのと同じく最下位にします。ペアと助詞のあるペアの重みは、それぞれ上のペアの BM25 の 6 つの値を試します。

| 方法 | 重み | dev の nDCG@10 | test の nDCG@10 | test の MRR@10 | 単語だけに対する p |
| --- | --- | --- | --- | --- | --- |
| 単語だけ、`query any` | - | 0.6018 | 0.2776 | 0.4534 | - |
| 単語 + 重み × ペアの BM25、`query any` | ペア 0、助詞のあるペア 0 | 0.6018 | 0.2776 | 0.4534 | 1.0000 |
| 単語 + 重み × ペアの BM25、`query any`、節の前の重み | ペア 1、助詞のあるペア 2 | - | 0.2805 | 0.4428 | 0.5777 |

この文は JQaRA の候補にうまく順位を付けられず、ペアも役立ちません。dev で最もよい重みはどちらも 0 で、節の重み 1 と 2 は test の nDCG@10 を 0.0029 上げるだけで、検定では偶然と区別できません。`query any` では、単語の IDF は問題のどれかの単語を持つ候補についてのもので、問題のほぼどの候補もどれかを持ちます。節の単語が見つける候補のうち、dev で 99.6%、test で 99.9% は単語の値が 0.001 未満です。その単語だけでは 0.2776 で、例の文節の OR は 0.4442 です。節は、グループごとに話題の違う例の文書を並べる重みを残しています。1 つの話題の文書を並べるには、例の方が向いています。

リポジトリのルートで、JQaRA の 2 つのファイルと、IPADIC とその係り受けのモデルを組み込んだ拡張で実行します。モデルは節のペアの表に必要です。ビルドの後、32 コアのマシンで約 1 分かかります。

```shell
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/dev-00000-of-00001.parquet
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/test-00000-of-00001.parquet
make build FEATURES=embed-ipadic,embed-dependency-ipadic
LINDERA_SQLITE_LIB_DIR=$PWD/target/release cargo run --release --manifest-path eval/Cargo.toml -- dev-00000-of-00001.parquet test-00000-of-00001.parquet
```

`make test-features`（[テスト](../development/testing.md)）は、JQaRA のファイルなしで、このプログラムのテストを流します。その 1 つは、例の最初のクエリについて例の文書の特徴を計算し、例と[ペアの索引](dependency_pairs.md#ペアの索引)の出力と照らします。
