//! The indexes of dependency pairs of the section "Index the pairs" of the page of the
//! documentation `docs/src/guide/dependency_pairs.md`: runs its statements and its query, as they
//! are written there, on the documents and the queries of the examples (`examples/documents.tsv`
//! and `examples/queries.tsv`), and compares the output with the one the section shows. The
//! Japanese page, `docs/ja/src/guide/dependency_pairs.md`, has to have the same blocks.
//!
//! The extension in `LINDERA_SQLITE_LIB_DIR` has to embed IPADIC and the model of the dependency
//! filter for it (the features `embed-ipadic` and `embed-dependency-ipadic`), which the feature
//! `dependency-pair-indexes` of this package says. `LINDERA_SQLITE_LIB_DIR` has to be absolute:
//! the statements name the configurations from the root of the repository, which the tests make
//! their working directory.

use std::path::Path;

use lindera_sqlite_e2e::open_with_extension;
use lindera_sqlite_examples::{documents, queries, quoted};
use rusqlite::{Connection, params};

/// The page of the section, and the Japanese one, from the root of the repository.
const PAGE: &str = "docs/src/guide/dependency_pairs.md";
const JAPANESE_PAGE: &str = "docs/ja/src/guide/dependency_pairs.md";

/// The markers of the blocks of the section in the pages.
const STATEMENTS: (&str, &str) = (
    "<!-- the statements of dependency_pair_indexes -->",
    "<!-- end of the statements of dependency_pair_indexes -->",
);
const QUERY: (&str, &str) = (
    "<!-- the query of dependency_pair_indexes -->",
    "<!-- end of the query of dependency_pair_indexes -->",
);
const OUTPUT: (&str, &str) = (
    "<!-- the output of dependency_pair_indexes -->",
    "<!-- end of the output of dependency_pair_indexes -->",
);

/// Makes the root of the repository the working directory, where the statements find the
/// configurations, and returns the page `path`.
fn page(path: &str) -> String {
    std::env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."))
        .expect("the root of the repository should be a directory");
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path} should read: {e}"))
}

/// The lines of the code block between two markers of a page, without its fences.
fn block(page: &str, (start, end): (&str, &str)) -> String {
    let lines: Vec<&str> = page.lines().collect();
    let first = lines
        .iter()
        .position(|line| *line == start)
        .unwrap_or_else(|| panic!("the page should have {start}"));
    let last = lines
        .iter()
        .position(|line| *line == end)
        .unwrap_or_else(|| panic!("the page should have {end}"));
    let fences: Vec<usize> = (first..last)
        .filter(|&index| lines[index].starts_with("```"))
        .collect();
    assert_eq!(fences.len(), 2, "one code block between {start} and {end}");
    lines[fences[0] + 1..fences[1]].join("\n")
}

/// A database with the tables of the statements and the documents of the example.
fn database(page: &str) -> Connection {
    let connection = open_with_extension();
    connection
        .execute_batch(&block(page, STATEMENTS))
        .expect("the statements of the page should run");
    for (name, text) in documents() {
        connection
            .execute(
                "INSERT INTO docs (name, text) VALUES (?1, ?2)",
                params![name, text],
            )
            .expect("a document should be added");
    }
    connection
}

/// The terms that the index `table` holds for the document `name`, in their order.
fn terms(connection: &Connection, table: &str, name: &str) -> Vec<String> {
    connection
        .execute_batch(&format!(
            "CREATE VIRTUAL TABLE IF NOT EXISTS {table}_terms USING fts5vocab({table}, 'instance')"
        ))
        .expect("a table of the terms should be created");
    let mut statement = connection
        .prepare(&format!(
            "SELECT term FROM {table}_terms
             WHERE doc = (SELECT id FROM docs WHERE name = ?1) ORDER BY offset"
        ))
        .expect("the terms should be selected");
    statement
        .query_map([name], |row| row.get(0))
        .expect("the terms should be read")
        .collect::<Result<_, _>>()
        .expect("each term should be read")
}

#[test]
fn it_indexes_each_pair_as_one_term() {
    let connection = database(&page(PAGE));
    assert_eq!(
        terms(&connection, "docs_pairs", "C1"),
        ["頭痛>治す", "治す>薬", "薬>買う"]
    );
    assert_eq!(
        terms(&connection, "docs_particles", "C1"),
        ["頭痛/を>治す", "薬/を>買う"]
    );
}

#[test]
fn it_finds_the_documents_as_the_page_shows() {
    let page = page(PAGE);
    let connection = database(&page);
    let mut statement = connection
        .prepare(&block(&page, QUERY))
        .expect("the query of the page should prepare");
    let mut output = Vec::new();
    for (name, text, _) in queries() {
        output.push(format!("{name} {text}"));
        let rows = statement
            .query_map([quoted(text)], |row| {
                Ok((
                    row.get::<_, String>("name")?,
                    row.get::<_, String>("text")?,
                    row.get::<_, f64>("words")?,
                    row.get::<_, f64>("pairs")?,
                    row.get::<_, f64>("particles")?,
                    row.get::<_, f64>("total")?,
                ))
            })
            .expect("the query should run");
        for (place, row) in (1..).zip(rows) {
            let (document, body, words, pairs, particles, total) = row.expect("a row");
            output.push(format!(
                "   {place}. {total:5.2}  {document} {body}  \
                 (words {words:.2}, pairs {pairs:.2}, particles {particles:.2})"
            ));
        }
    }
    assert_eq!(output.join("\n"), block(&page, OUTPUT));
}

#[test]
fn it_has_the_same_blocks_in_both_languages() {
    let english = page(PAGE);
    let japanese = page(JAPANESE_PAGE);
    for markers in [STATEMENTS, QUERY, OUTPUT] {
        assert_eq!(
            block(&japanese, markers),
            block(&english, markers),
            "{JAPANESE_PAGE} should have the block of {PAGE} after {}",
            markers.0
        );
    }
}

#[test]
fn it_keeps_the_indexes_in_step_with_the_table_of_the_text() {
    let connection = database(&page(PAGE));
    let found = |table: &str| -> Vec<String> {
        let mut statement = connection
            .prepare(&format!(
                "SELECT docs.name FROM {table} JOIN docs ON docs.id = {table}.rowid
                 WHERE {table} MATCH ?1 ORDER BY docs.id"
            ))
            .expect("the query should prepare");
        statement
            .query_map([quoted("犬が人を噛んだ")], |row| row.get(0))
            .expect("the query should run")
            .collect::<Result<_, _>>()
            .expect("each name should be read")
    };
    assert_eq!(found("docs_particles"), ["A1", "A2", "A4", "A7"]);

    connection
        .execute(
            "UPDATE docs SET text = '犬が人を噛んだ。' WHERE name = 'A3'",
            [],
        )
        .expect("a document should be updated");
    connection
        .execute("DELETE FROM docs WHERE name = 'A1'", [])
        .expect("a document should be deleted");
    assert_eq!(found("docs_particles"), ["A2", "A3", "A4", "A7"]);
    for table in ["docs_words", "docs_pairs", "docs_particles"] {
        connection
            .execute(
                &format!("INSERT INTO {table} ({table}, rank) VALUES ('integrity-check', 1)"),
                [],
            )
            .unwrap_or_else(|e| panic!("{table} should match docs: {e}"));
    }
}

#[test]
fn it_refuses_a_wrong_argument_of_tokenize() {
    page(PAGE);
    let connection = open_with_extension();
    for arguments in [
        "bogus",
        "config",
        "query phrase",
        "config 'resources/missing.yml'",
    ] {
        let error = connection
            .execute_batch(&format!(
                "CREATE VIRTUAL TABLE wrong USING fts5(text, tokenize = \"lindera_tokenizer {arguments}\")"
            ))
            .expect_err(arguments);
        assert!(
            error.to_string().contains("error in tokenizer constructor"),
            "{arguments}: {error}"
        );
    }
}
