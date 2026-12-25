"""The tests of the example of Wikinews. They need no embedding model: a fake one stands in.

The tests of the database and of the server load the extension of lindera-sqlite, built with
the dependency filter, from the path in LINDERA_SQLITE_EXTENSION, or from the file that the
build makes in target/release or target/debug of the repository, whose name depends on the
platform. They read the dictionary and the model of the dependency filter that index.py
downloaded into examples/wikinews/data/, or, with an extension that was built with them inside
(the features embed-ipadic and embed-dependency-ipadic), those. The tests download nothing, and
are skipped when no extension makes the dependency pairs either way.

Run them from the root of the repository:

    python -m unittest discover -s examples/wikinews -v
"""

import json
import math
import os
import sqlite3
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.request
from pathlib import Path

import index
import search
import server

ROOT = Path(__file__).resolve().parent.parent.parent

# The file of the extension that the build makes, as cargo names a cdylib on each platform: with
# `lib` and `.dylib` on macOS, without `lib` on Windows, and with `lib` and `.so` elsewhere.
LIBRARY = {"darwin": "liblindera_sqlite.dylib", "win32": "lindera_sqlite.dll"}.get(sys.platform, "liblindera_sqlite.so")

# The configurations of the tests are written here, and removed when the tests end.
CONFIGURATIONS = tempfile.TemporaryDirectory()


def sources():
    """The places where the dictionary and the model of the dependency filter may be: the files
    that index.py downloaded, when both are there, then the inside of the extension."""
    downloaded = index.resource_paths(index.lindera_version())
    if all(path.exists() for path in downloaded):
        yield "downloaded", downloaded
    yield "embedded", (search.EMBEDDED, search.EMBEDDED)


def makes_pairs(candidate, configurations):
    """Whether the extension at `candidate` can make an FTS5 table of the dependency pairs with
    `configurations`: one built without the dependency filter fails to, and so does one that
    is told to read a dictionary that it does not have inside."""
    connection = search.connect(":memory:", candidate)
    try:
        option = search.tokenize_option(configurations["articles_pairs"])
        connection.execute(f"CREATE VIRTUAL TABLE probe USING fts5(text, tokenize = {option})")
        return True
    except sqlite3.OperationalError:
        return False
    finally:
        connection.close()


def extension():
    """The built extension of lindera-sqlite that makes the dependency pairs, with the
    configurations that it makes them with, or None twice."""
    candidates = [os.environ.get("LINDERA_SQLITE_EXTENSION")] + [
        ROOT / "target" / profile / LIBRARY for profile in ("release", "debug")
    ]
    for candidate in candidates:
        if not candidate or not Path(candidate).is_file():
            continue
        for name, (dictionary, model) in sources():
            configurations = search.write_configurations(Path(CONFIGURATIONS.name) / name, dictionary, model)
            if makes_pairs(candidate, configurations):
                return Path(candidate), configurations
    return None, None


EXTENSION, CONFIGURATION_FILES = extension()

# The articles of the tests, as `read_dump` gives them.
ARTICLES = [
    {"id": 11, "title": "東北で地震", "text": "東北地方で大きな地震が起きた。津波の心配はない。", "categories": ["日本", "気象"], "created": "2024-01-01T00:00:00Z"},
    {"id": 12, "title": "市長選挙", "text": "市長を選ぶ選挙が行われ、新人が当選した。", "categories": ["政治"], "created": "2024-02-01T00:00:00Z"},
    {"id": 13, "title": "野球の決勝", "text": "高校野球の決勝で投手が完封した。", "categories": ["スポーツ"], "created": "2024-03-01T00:00:00Z"},
    {"id": 14, "title": "避難の訓練", "text": "学校で地震に備える訓練を行った。", "categories": ["社会"], "created": "2024-04-01T00:00:00Z"},
    # Two articles with the same words, in the two directions of the relation.
    {"id": 15, "title": "事件", "text": "人が犬を噛んだ。", "categories": [], "created": "2024-05-01T00:00:00Z"},
    {"id": 16, "title": "事件", "text": "犬が人を噛んだ。", "categories": [], "created": "2024-05-02T00:00:00Z"},
]


class FakeEmbedder:
    """An embedder that counts three words in a text, so that texts on the same subject are near."""

    WORDS = ("地震", "選挙", "野球")
    dimension = len(WORDS)

    def documents(self, texts, batch_size=16):
        return [self.query(text) for text in texts]

    def query(self, text):
        counts = [text.count(word) + 0.01 for word in self.WORDS]
        norm = math.sqrt(sum(count * count for count in counts))
        return [count / norm for count in counts]


def build(database):
    """Makes the database of the tests at `database`."""
    embedder = FakeEmbedder()
    connection = search.connect(database, EXTENSION)
    search.create_schema(connection, embedder.dimension, CONFIGURATION_FILES)
    search.insert_articles(
        connection, ARTICLES, embedder.documents([search.document_text(article) for article in ARTICLES])
    )
    search.set_meta(connection, {"dump": "20240101", "model": "fake", "revision": ""})
    connection.commit()
    connection.close()


class ReadDumpTest(unittest.TestCase):
    def test_reads_the_articles_and_skips_the_rest(self):
        lines = [
            json.dumps({"index": {"_id": 1}}),
            json.dumps({"page_id": 1, "namespace": 0, "title": "記事", "text": "本文\x02です。", "category": ["日本"], "create_timestamp": "2024-01-01T00:00:00Z"}, ensure_ascii=False),
            json.dumps({"index": {"_id": 2}}),
            json.dumps({"page_id": 2, "namespace": 0, "title": "転送", "text": ""}, ensure_ascii=False),
            json.dumps({"index": {"_id": 3}}),
            json.dumps({"page_id": 3, "namespace": 4, "title": "方針", "text": "方針の本文"}, ensure_ascii=False),
            "",
        ]
        self.assertEqual(
            list(search.read_dump(lines)),
            [{"id": 1, "title": "記事", "text": "本文 です。", "categories": ["日本"], "created": "2024-01-01T00:00:00Z"}],
        )


class WriteConfigurationsTest(unittest.TestCase):
    def test_names_the_dictionary_and_the_model_by_their_paths(self):
        with tempfile.TemporaryDirectory() as directory:
            configurations = search.write_configurations(directory, "/somewhere/ipadic", "/somewhere/dependency.model")
            self.assertEqual(set(configurations), set(search.INDEXES))
            texts = {table: Path(file).read_text(encoding="utf-8") for table, file in configurations.items()}
        for table, text in texts.items():
            with self.subTest(table=table):
                self.assertIn('dictionary: "/somewhere/ipadic"', text)
                self.assertNotIn(search.EMBEDDED, text)
        # The table of the words has no dependency filter, and so no model.
        self.assertNotIn("dependency.model", texts["articles_fts"])
        for table in ("articles_pairs", "articles_particles"):
            with self.subTest(table=table):
                self.assertIn('model: "/somewhere/dependency.model"', texts[table])

    def test_changes_nothing_else_of_the_configurations_of_the_repository(self):
        with tempfile.TemporaryDirectory() as directory:
            configurations = search.write_configurations(directory, search.EMBEDDED, search.EMBEDDED)
            for table, source in search.INDEXES.items():
                with self.subTest(table=table):
                    written = Path(configurations[table]).read_text(encoding="utf-8")
                    original = Path(source).read_text(encoding="utf-8")
                    # The copy is the file of the repository after a header of comments.
                    self.assertTrue(written.endswith(original))
                    header = written[: -len(original)]
                    self.assertTrue(all(line.startswith("#") for line in header.splitlines()))

    def test_refuses_a_path_that_would_break_the_configuration(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(ValueError):
                search.write_configurations(directory, '/some"where', "/somewhere/dependency.model")


class LinderaVersionTest(unittest.TestCase):
    def test_is_a_version_that_names_the_archives_of_a_release(self):
        version = index.lindera_version()
        self.assertRegex(version, r"^\d+\.\d+\.\d+$")
        dictionary, model = index.resource_paths(version, Path("/data"))
        self.assertEqual(dictionary, Path(f"/data/lindera-{version}/lindera-ipadic"))
        self.assertEqual(model, Path(f"/data/lindera-{version}/lindera-dependency-ipadic/dependency.model"))


class RrfTest(unittest.TestCase):
    def test_sums_the_reciprocals_of_the_places(self):
        fused = search.rrf([["a", "b", "c"], ["b", "d"]])
        self.assertEqual([name for name, _ in fused], ["b", "a", "d", "c"])
        scores = dict(fused)
        self.assertAlmostEqual(scores["b"], 1 / 62 + 1 / 61)
        self.assertAlmostEqual(scores["a"], 1 / 61)
        self.assertAlmostEqual(scores["d"], 1 / 62)
        self.assertAlmostEqual(scores["c"], 1 / 63)

    def test_puts_equals_in_the_order_of_their_ids(self):
        self.assertEqual([name for name, _ in search.rrf([[2], [1]])], [1, 2])


class SegmentsTest(unittest.TestCase):
    def test_splits_a_snippet_at_the_marks(self):
        snippet = f"大きな{search.MARK_START}地震{search.MARK_END}が{search.MARK_START}起きた{search.MARK_END}"
        self.assertEqual(
            search.segments(snippet), [["大きな", False], ["地震", True], ["が", False], ["起きた", True]]
        )

    def test_keeps_a_snippet_without_marks(self):
        self.assertEqual(search.segments("本文"), [["本文", False]])


class ParametersTest(unittest.TestCase):
    def test_reads_the_parameters(self):
        self.assertEqual(
            server.parameters("q=%E5%9C%B0%E9%9C%87&mode=keyword&limit=3&dependency=off"),
            ("地震", "keyword", 3, False),
        )
        self.assertEqual(server.parameters("q=a"), ("a", "hybrid", server.DEFAULT_LIMIT, True))

    def test_refuses_what_it_cannot_answer(self):
        for query_string in ("", "q=+", "q=a&mode=other", "q=a&limit=0", "q=a&limit=51", "q=a&limit=x", "q=a&dependency=false", "q=" + "a" * 501):
            with self.subTest(query_string=query_string[:20]), self.assertRaises(server.BadRequest):
                server.parameters(query_string)


@unittest.skipIf(EXTENSION is None, "no built extension of lindera-sqlite with the dependency filter")
class SearchTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.directory = tempfile.TemporaryDirectory()
        cls.database = Path(cls.directory.name) / "test.db"
        build(cls.database)
        # Read-only, as the server opens it.
        cls.connection = search.connect(cls.database, EXTENSION, readonly=True)
        cls.embedder = FakeEmbedder()

    @classmethod
    def tearDownClass(cls):
        cls.connection.close()
        cls.directory.cleanup()

    def ids(self, query, mode):
        return [result["id"] for result in search.search(self.connection, self.embedder, query, mode)["results"]]

    def test_terms_are_the_base_forms_of_the_content_words(self):
        self.assertEqual(search.terms(self.connection, "地震が起きました"), ["地震", "起きる"])
        self.assertEqual(search.terms(self.connection, "が"), [])

    def test_pairs_are_the_dependencies_of_the_query(self):
        self.assertEqual(
            search.pairs(self.connection, "犬が人を噛んだ"),
            {"articles_pairs": ["人>噛む", "犬>噛む"], "articles_particles": ["人/を>噛む", "犬/が>噛む"]},
        )

    def test_dependencies_put_the_article_with_the_relation_of_the_query_first(self):
        # Without the dependencies, the two articles have the same words and the same score, and
        # come in the order of their ids.
        off = search.search(self.connection, self.embedder, "犬が人を噛んだ", "keyword", dependency=False)
        self.assertEqual([entry["id"] for entry in off["results"]], [15, 16])
        self.assertEqual(off["results"][0]["keyword"]["score"], off["results"][1]["keyword"]["score"])
        self.assertEqual((off["dependency"], off["pairs"]), (False, []))
        self.assertEqual(off["results"][0]["keyword"]["pairs"], [])

        # With them, both have the two pairs without the particle, and the article where the
        # dog bites has the two with it too.
        on = search.search(self.connection, self.embedder, "犬が人を噛んだ", "keyword", dependency=True)
        self.assertEqual([entry["id"] for entry in on["results"]], [16, 15])
        self.assertEqual((on["dependency"], on["pairs"]), (True, ["人>噛む", "犬>噛む", "人/を>噛む", "犬/が>噛む"]))
        first, second = (entry["keyword"] for entry in on["results"])
        self.assertEqual(first["pairs"], ["人>噛む", "犬>噛む", "人/を>噛む", "犬/が>噛む"])
        self.assertEqual(second["pairs"], ["人>噛む", "犬>噛む"])
        self.assertAlmostEqual(first["score"], first["words"] + 2 * search.WEIGHT_PAIR + 2 * search.WEIGHT_PARTICLE)
        self.assertAlmostEqual(second["score"], second["words"] + 2 * search.WEIGHT_PAIR)
        self.assertEqual(first["words"], off["results"][0]["keyword"]["score"])

    def test_dependencies_reach_the_hybrid_through_the_keywords(self):
        on = search.search(self.connection, self.embedder, "犬が人を噛んだ", "hybrid", dependency=True)
        places = {entry["id"]: entry["keyword"]["place"] for entry in on["results"] if entry["keyword"]}
        self.assertEqual((places[16], places[15]), (1, 2))

    def test_vectors_do_not_use_the_dependencies(self):
        result = search.search(self.connection, self.embedder, "犬が人を噛んだ", "vector", dependency=True)
        self.assertEqual((result["dependency"], result["pairs"]), (False, []))

    def test_keywords_find_an_inflected_word(self):
        result = search.search(self.connection, self.embedder, "起きる", "keyword")
        self.assertEqual([entry["id"] for entry in result["results"]], [11])
        self.assertEqual(
            result["results"][0]["snippet"],
            [["東北地方で大きな地震が", False], ["起き", True], ["た。津波の心配はない。", False]],
        )
        self.assertIsNone(result["results"][0]["vector"])

    def test_keywords_are_an_or_of_the_words(self):
        self.assertEqual(sorted(self.ids("選挙と野球", "keyword")), [12, 13])

    def test_keywords_without_a_content_word_find_nothing(self):
        self.assertEqual(self.ids("が", "keyword"), [])

    def test_vectors_put_the_nearest_first(self):
        result = search.search(self.connection, self.embedder, "野球", "vector")
        self.assertEqual(result["results"][0]["id"], 13)
        self.assertEqual(result["results"][0]["vector"]["place"], 1)
        self.assertIsNone(result["results"][0]["keyword"])
        self.assertEqual(result["terms"], [])
        # An article that the keywords do not find has the opening of its text for a snippet.
        self.assertEqual(result["results"][0]["snippet"], [["高校野球の決勝で投手が完封した。", False]])

    def test_hybrid_fuses_the_two_rankings(self):
        result = search.search(self.connection, self.embedder, "地震", "hybrid")
        first, second = result["results"][:2]
        # The two articles with the word are the two first of both rankings.
        self.assertEqual(sorted([first["id"], second["id"]]), [11, 14])
        for entry in (first, second):
            self.assertAlmostEqual(
                entry["score"], 1 / (60 + entry["keyword"]["place"]) + 1 / (60 + entry["vector"]["place"])
            )
        # The others come from the vectors alone.
        self.assertEqual(len(result["results"]), len(ARTICLES))
        self.assertIsNone(result["results"][-1]["keyword"])

    def test_limit_cuts_the_results(self):
        result = search.search(self.connection, self.embedder, "地震", "hybrid", limit=1)
        self.assertEqual(len(result["results"]), 1)

    def test_a_result_has_the_article(self):
        (entry,) = search.search(self.connection, self.embedder, "選挙", "keyword")["results"]
        self.assertEqual(entry["title"], "市長選挙")
        self.assertEqual(entry["url"], "https://ja.wikinews.org/?curid=12")
        self.assertEqual(entry["categories"], ["政治"])
        self.assertEqual(entry["created"], "2024-02-01T00:00:00Z")

    def test_refuses_an_unknown_way(self):
        with self.assertRaises(ValueError):
            search.search(self.connection, self.embedder, "地震", "other")


@unittest.skipIf(EXTENSION is None, "no built extension of lindera-sqlite with the dependency filter")
class ServerTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.directory = tempfile.TemporaryDirectory()
        database = Path(cls.directory.name) / "test.db"
        build(database)
        cls.connection = search.connect(database, EXTENSION, readonly=True)
        cls.server = server.make_server(server.Application(cls.connection, FakeEmbedder()), "127.0.0.1", 0)
        cls.server.RequestHandlerClass.log_message = lambda *args: None
        cls.thread = threading.Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()
        cls.base = f"http://127.0.0.1:{cls.server.server_address[1]}"

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()
        cls.thread.join()
        cls.connection.close()
        cls.directory.cleanup()

    def get(self, path):
        try:
            with urllib.request.urlopen(self.base + path) as response:
                return response.status, response.headers["Content-Type"], response.read()
        except urllib.error.HTTPError as error:
            with error:
                return error.code, error.headers["Content-Type"], error.read()

    def test_serves_the_page(self):
        status, content_type, body = self.get("/")
        self.assertEqual((status, content_type), (200, "text/html; charset=utf-8"))
        self.assertIn(b"/api/search", body)

    def test_searches(self):
        status, content_type, body = self.get("/api/search?q=%E5%9C%B0%E9%9C%87&mode=hybrid&limit=2")
        self.assertEqual((status, content_type), (200, "application/json; charset=utf-8"))
        result = json.loads(body)
        self.assertEqual(result["terms"], ["地震"])
        self.assertEqual(sorted(entry["id"] for entry in result["results"]), [11, 14])
        self.assertIn("milliseconds", result)

    def test_tells_what_the_database_has(self):
        status, _, body = self.get("/api/info")
        self.assertEqual(status, 200)
        self.assertEqual(
            json.loads(body), {"articles": len(ARTICLES), "dump": "20240101", "model": "fake", "revision": ""}
        )

    def test_turns_the_dependencies_on_and_off(self):
        query = "/api/search?q=%E7%8A%AC%E3%81%8C%E4%BA%BA%E3%82%92%E5%99%9B%E3%82%93%E3%81%A0&mode=keyword"
        on = json.loads(self.get(query)[2])
        off = json.loads(self.get(query + "&dependency=off")[2])
        self.assertEqual((on["dependency"], [entry["id"] for entry in on["results"]]), (True, [16, 15]))
        self.assertEqual((off["dependency"], [entry["id"] for entry in off["results"]]), (False, [15, 16]))

    def test_refuses_a_bad_request(self):
        status, _, body = self.get("/api/search?q=")
        self.assertEqual(status, 400)
        self.assertIn("error", json.loads(body))

    def test_does_not_find_another_path(self):
        self.assertEqual(self.get("/../search.py")[0], 404)
        self.assertEqual(self.get("/static/index.html")[0], 404)


if __name__ == "__main__":
    unittest.main()
