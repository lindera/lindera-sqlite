"""Serves a page and a JSON API that search the articles of Wikinews in the database that
index.py made, by keywords, by vectors, and by the hybrid of the two.

- `GET /`: the page;
- `GET /api/search?q=<query>&mode=<keyword|vector|hybrid>&dependency=<on|off>&limit=<1 to 50>`:
  the results; with `dependency=on`, which is the default, the keywords count the dependency
  pairs of the query too;
- `GET /api/info`: the number of the articles, the dump and the embedding model of the database.

The server is the HTTP server of the standard library of Python, for a demonstration on one
machine: it listens on the loopback address unless --host says otherwise, and answers one search
at a time.

Run it from the root of the repository, with the extension built with IPADIC and the dependency
filter (cargo build --release --features=embed-ipadic,embed-dependency-ipadic):

    python examples/wikinews/server.py --extension target/release/liblindera_sqlite.so

How a request is answered, from the top to the bottom of this file:

1. `ThreadingHTTPServer` accepts a connection and starts a thread for it.
2. The thread makes a `Handler` and calls its `do_GET`, which looks at the path of the URL.
3. For `/api/search`, `parameters` reads and checks the query string, and `Application.search`
   runs the search of search.py under a lock.
4. The handler writes the result as JSON. The page (static/index.html) asks for it with
   `fetch`, and draws the results.
"""

import argparse
import json
import sys
import threading
import time
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

# search.py, in the directory of this script. Python puts the directory of the script that it
# runs on its path of modules, so the plain name is enough.
import search

HERE = Path(__file__).resolve().parent

# The page, and the database that index.py makes by default.
PAGE = HERE / "static" / "index.html"
DATABASE = HERE / "data" / "wikinews.db"

# The number of results of a search without `limit`, the largest that `limit` can ask for, and the
# longest query, in characters. A server should not do as much work as a request asks for without
# a bound: anyone who can reach it could keep it busy.
DEFAULT_LIMIT = 10
MAX_LIMIT = 50
MAX_QUERY = 500


class BadRequest(Exception):
    """A request that the API cannot answer, with a message for its sender.

    The handler turns it into the status 400 (Bad Request), which tells the sender that the
    request is wrong, not the server.
    """


class Application:
    """The database and the embedding model, which the threads of the server use one at a time.

    The server answers each request in a thread of its own, but there is one connection to
    SQLite and one model. A connection of `sqlite3` must not run two statements from two threads
    at the same moment, so a lock lets one thread in at a time, and the others wait. That is
    simple, and enough for a demonstration; a server with many users would keep a connection for
    each thread.
    """

    def __init__(self, connection, embedder):
        self.connection = connection
        self.embedder = embedder
        self.lock = threading.Lock()

    def search(self, query, mode, limit, dependency):
        """The results of a search, with the time that it took, in milliseconds."""
        # `with self.lock` takes the lock, and gives it back at the end of the block, even when
        # the search raises an exception.
        with self.lock:
            # perf_counter() is a clock for measuring durations: unlike time.time(), it never
            # goes backwards when the clock of the machine is set.
            started = time.perf_counter()
            result = search.search(self.connection, self.embedder, query, mode, limit, dependency)
            result["milliseconds"] = round((time.perf_counter() - started) * 1000, 1)
            return result

    def info(self):
        """What the database has: the number of its articles, its dump and its embedding model."""
        with self.lock:
            meta = search.get_meta(self.connection)
            (articles,) = self.connection.execute("SELECT count(*) FROM articles").fetchone()
        return {
            "articles": articles,
            "dump": meta.get("dump", ""),
            "model": meta.get("model", ""),
            "revision": meta.get("revision", ""),
        }


def parameters(query_string):
    """The query, the way to search, the number of results, and whether to use the dependencies,
    that a request for a search asks for, or BadRequest.

    `query_string` is what follows the `?` of the URL, such as `q=%E5%9C%B0%E9%9C%87&mode=keyword`.
    Everything in it comes from outside, so each value is checked before it is used.
    """
    # parse_qs decodes the percent-encoding (%E5%9C%B0 is 地) and gives a dictionary of lists,
    # as a name can come more than once: {"q": ["地震"], "mode": ["keyword"]}. The first value
    # of each name is taken.
    values = parse_qs(query_string, keep_blank_values=True)
    query = values.get("q", [""])[0].strip()
    if not query:
        raise BadRequest("the parameter q is empty")
    if len(query) > MAX_QUERY:
        raise BadRequest(f"the parameter q is longer than {MAX_QUERY} characters")
    mode = values.get("mode", ["hybrid"])[0]
    if mode not in search.MODES:
        raise BadRequest(f"the parameter mode is not one of {', '.join(search.MODES)}")
    try:
        limit = int(values.get("limit", [str(DEFAULT_LIMIT)])[0])
    except ValueError:
        # `from None` leaves the ValueError out of the traceback: the BadRequest says it all.
        raise BadRequest("the parameter limit is not a number") from None
    if not 1 <= limit <= MAX_LIMIT:
        raise BadRequest(f"the parameter limit is not between 1 and {MAX_LIMIT}")
    # A switch has two values, and anything else is refused, not taken for one of them: a
    # sender who writes `dependency=false` should learn that it is not understood, and not
    # get the results of `on` without a word.
    dependency = values.get("dependency", ["on"])[0]
    if dependency not in ("on", "off"):
        raise BadRequest("the parameter dependency is not on or off")
    return query, mode, limit, dependency == "on"


def handler_of(application):
    """The class of the handlers of the requests for `application`.

    `http.server` wants a class, and makes an object of it for each request by itself, so there
    is no place to hand the application to that object. The class is therefore defined inside
    this function, where its methods can see the argument `application` (a closure).
    """

    class Handler(BaseHTTPRequestHandler):
        # What the header `Server` of a response says.
        server_version = "lindera-sqlite-wikinews"

        def do_GET(self):
            """Answers a GET request. `http.server` calls the method `do_<METHOD>` of a request,
            and answers 501 by itself for a method without one, such as POST here."""
            # self.path is the path and the query string, such as "/api/search?q=...";
            # urlsplit takes them apart.
            url = urlsplit(self.path)
            try:
                # The paths that the server knows are compared as whole strings, and the one
                # file that it serves has a fixed path. No path of a request is ever joined to
                # a directory, so a request such as "/../search.py" cannot read another file.
                if url.path == "/":
                    self.respond(HTTPStatus.OK, "text/html; charset=utf-8", PAGE.read_bytes())
                elif url.path == "/api/search":
                    self.respond_json(HTTPStatus.OK, application.search(*parameters(url.query)))
                elif url.path == "/api/info":
                    self.respond_json(HTTPStatus.OK, application.info())
                else:
                    self.respond_json(HTTPStatus.NOT_FOUND, {"error": "not found"})
            except BadRequest as error:
                self.respond_json(HTTPStatus.BAD_REQUEST, {"error": str(error)})
            except Exception as error:
                # Anything else is a fault of the server: the status 500. Its cause goes to
                # the log, not to the sender, who has no use for the details of the inside.
                self.log_error("%s: %r", self.path, error)
                self.respond_json(HTTPStatus.INTERNAL_SERVER_ERROR, {"error": "the search failed"})

        def respond_json(self, status, value):
            """Sends `value` as JSON."""
            self.respond(
                status,
                "application/json; charset=utf-8",
                # ensure_ascii=False keeps the Japanese text as it is, in UTF-8, where the
                # default would write each character as an escape of six characters.
                json.dumps(value, ensure_ascii=False).encode("utf-8"),
            )

        def respond(self, status, content_type, body):
            """Sends a response: the status line, the headers, an empty line, then the body."""
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            # The length in bytes, by which the client knows where the body ends.
            self.send_header("Content-Length", str(len(body)))
            # Tells the browser to believe Content-Type, and not to guess a type from the body.
            self.send_header("X-Content-Type-Options", "nosniff")
            # The page and the results are not to be kept by the browser: a page edited while
            # the server runs is seen at the next load.
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

    return Handler


def make_server(application, host, port):
    """A server for `application` that listens on `host` and `port`; the port 0 takes a free one.

    ThreadingHTTPServer answers each connection in a thread of its own, so that a slow client
    does not keep the others waiting.
    """
    return ThreadingHTTPServer((host, port), handler_of(application))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--extension", required=True, help="the built extension of lindera-sqlite")
    parser.add_argument("--database", default=DATABASE, help=f"the database of index.py (default: {DATABASE})")
    # 127.0.0.1 is the loopback address: the server is reached from this machine alone. With
    # --host 0.0.0.0 it listens on every address of the machine, and others on the network can
    # reach it; the example has no authentication, so do that on a network you trust alone.
    parser.add_argument("--host", default="127.0.0.1", help="the address to listen on (default: 127.0.0.1)")
    parser.add_argument("--port", type=int, default=8000, help="the port to listen on (default: 8000)")
    args = parser.parse_args()

    if not Path(args.database).is_file():
        sys.exit(f"no database at {args.database}: make it with index.py first")
    # The server reads the database and never writes it, so it opens it read-only: a mistake in
    # the code cannot change the articles.
    connection = search.connect(args.database, args.extension, readonly=True)
    # A database of an earlier version of the example has no index of the dependency pairs.
    if "config_articles_pairs" not in search.get_meta(connection):
        sys.exit(f"{args.database} has no index of the dependency pairs: make it again with index.py --force")
    # The model is loaded once, here, which takes a few seconds; every search then uses it.
    application = Application(connection, search.embedder_of(connection))
    server = make_server(application, args.host, args.port)
    host, port = server.server_address[:2]
    info = application.info()
    print(f"{info['articles']} articles of the dump {info['dump']}, embedded with {info['model']}")
    print(f"Listening on http://{host}:{port}/", flush=True)
    try:
        # Answers requests until Ctrl+C, which raises KeyboardInterrupt.
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
