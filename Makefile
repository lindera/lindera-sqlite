# make with no target lists the targets, as in lindera-duckdb.
.DEFAULT_GOAL := help

# The features of the tests of the IPADIC, UniDic and JUMAN configurations and of the dependency
# filter, which test-features runs and builds the extension with, and lint-features lints.
TEST_FEATURES := embed-ipadic,embed-unidic,embed-jumandic,embed-dependency-ipadic

# The features of the package e2e for its test `dependency_pair_indexes` and for its tests of
# lindera-sqlite in the process, which lint lints it with.
E2E_FEATURES := dependency-pair-indexes,in-process

# The features of the package of the examples in Rust for the Lindera of its example
# `dependency_pairs` with IPADIC, which test-features runs it with and lint lints it with.
EXAMPLES_FEATURES := embed-ipadic,embed-dependency-ipadic

# The features that debug, release and build build the extension with, on top of the default ones:
# none by default, as in a release, whose extension embeds no dictionary. The page "Embedded
# Dictionaries" of the documentation, docs/src/guide/embedded_dictionaries.md, lists them.
FEATURES ?=

# The Python that configure makes the venv with, and that dictionary unpacks the archives with. The
# scripts of a venv are in Scripts on Windows, and in bin elsewhere.
ifeq ($(OS),Windows_NT)
PYTHON ?= python
VENV_BIN := .venv/Scripts
else
PYTHON ?= python3
VENV_BIN := .venv/bin
endif

# Every target is phony: make would take a file or a directory of the same name, such as e2e, for
# an up-to-date target.
.PHONY: clean clean-all format check-format lint lint-features check-docs configure dictionary build \
	debug release test test-features test_debug test_release e2e e2e-release wasm test-wasm \
	bench tag help

# The root, which is lindera-sqlite, and e2e, examples/rust and eval are packages of their own, each
# with a Cargo.lock and a target directory of its own. The lint and the test targets run cargo with
# --locked on the two packages that use no other package of the repository by path, the root and
# examples/rust, as lint, check-docs and test of lindera-duckdb do: they build with the versions in
# Cargo.lock, and stop rather than update it when Cargo.toml needs other versions. e2e and eval use
# the root or examples/rust by path, and their Cargo.lock goes out of date when the dependencies of
# those change, so the targets run cargo on them without --locked.

# help lists the targets in sections. The text after ## on the line of a target is what help shows
# for it, under the section that the last line starting with ##@ names.

#############################################
### Targets of both lindera-duckdb and lindera-sqlite
#############################################

# These targets have the names, the descriptions and the options of the targets of lindera-duckdb,
# but for the names of the products (DuckDB and SQLite, DuckDB-Wasm and SQLite WASM), in the same
# order. Their commands are those that the SQLite extension needs.

##@ Targets of both lindera-duckdb and lindera-sqlite

# clean, format and check-format run cargo on each of the four packages. --all adds no package to
# the root, which has no dependency by path.
clean: ## Remove the outputs of the build
	cargo clean
	cargo clean --manifest-path e2e/Cargo.toml
	cargo clean --manifest-path examples/rust/Cargo.toml
	cargo clean --manifest-path eval/Cargo.toml

# make configure makes the venv again, make dictionary the files in .tmp, and
# examples/wikinews/index.py the dump, the dictionary, the model and the database of the example of
# Wikinews.
clean-all: clean ## Do what clean does, and remove the venv and the downloaded files
	rm -rf .venv .tmp examples/wikinews/data

format: ## Format the code
	cargo fmt --all
	cargo fmt --manifest-path e2e/Cargo.toml
	cargo fmt --manifest-path examples/rust/Cargo.toml
	cargo fmt --manifest-path eval/Cargo.toml

check-format: ## Check the format of the code, as the CI does
	cargo fmt --all -- --check
	cargo fmt --manifest-path e2e/Cargo.toml -- --check
	cargo fmt --manifest-path examples/rust/Cargo.toml -- --check
	cargo fmt --manifest-path eval/Cargo.toml -- --check

# lint runs clippy on the root with the features of test, on the root without the loadable
# extension (no default features), as an application links it, on the package e2e, on the examples
# in Rust, and on eval, the measurement of the page "Measuring the Weights" of the documentation.
lint: ## Run clippy on all targets, with warnings as errors
	cargo clippy --all-targets --locked --features=embed-cjk -- -D warnings
	cargo clippy --all-targets --locked --no-default-features --features=embed-ipadic -- -D warnings
	cargo clippy --manifest-path e2e/Cargo.toml --all-targets --features=$(E2E_FEATURES) -- -D warnings
	cargo clippy --manifest-path examples/rust/Cargo.toml --all-targets --locked --features=$(EXAMPLES_FEATURES) -- -D warnings
	cargo clippy --manifest-path eval/Cargo.toml --all-targets -- -D warnings

lint-features: ## Run clippy on all targets with the features of test-features, with warnings as errors
	cargo clippy --all-targets --locked --features=$(TEST_FEATURES) -- -D warnings

# rustdoc runs in each of the two modes of the crate: without the default features, as docs.rs
# builds it, with the functions that register the tokenizer in the process, and with the feature
# `extension` of the loadable extension. In each mode, the first pass documents the public items
# only and fails on a public item that links to a private one, or to an item of the other mode. The
# second adds the private items, whose documentation the first does not read.
check-docs: ## Check the documentation with rustdoc, with warnings as errors
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked --no-default-features
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked --no-default-features --document-private-items
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked --document-private-items

# configure makes the venv .venv of the examples in Python, examples/python and examples/wikinews,
# with PyTorch for the CPU, from its own index, and the packages of their requirements.txt. The
# examples load the extension into the sqlite3 of Python, so configure first checks that the Python
# can, and stops when it cannot: examples/python/README.md says how to get one that can.
configure: ## Make the venv of Python that the tests or the examples need
	$(PYTHON) -c 'import sqlite3; sqlite3.connect(":memory:").enable_load_extension(True)' || { echo "configure: $(PYTHON) does not load extensions into sqlite3; see examples/python/README.md" >&2; exit 1; }
	$(PYTHON) -m venv .venv
	$(VENV_BIN)/pip install torch==2.15.0 --index-url https://download.pytorch.org/whl/cpu
	$(VENV_BIN)/pip install -r examples/python/requirements.txt -r examples/wikinews/requirements.txt

# dictionary downloads a dictionary and the model of the dependency filter for it from the release
# of Lindera, IPADIC by default, as lindera-duckdb does, for the examples in Python, which name them
# by their paths, and for the end-to-end tests. It writes two configurations that name them in place
# of the embedded ones, which an extension with no dictionary inside can load:
#
# - TEST_CONFIG_FILE, the configuration in resources/ for the dictionary, with its filters
# - PAIRS_CONFIG_FILE, the one of resources/lindera-dependency-pairs.yml
#
# The paths are relative to the repository, as in lindera-duckdb, and the extension reads them from
# the working directory of the process that loads it. The Python unpacks the archives: the Git Bash
# of Windows has no unzip. A second run downloads nothing.
LINDERA_VERSION ?= 7.4.3
LINDERA_DICTIONARY ?= ipadic
DICTIONARY_ZIP := .tmp/lindera-$(LINDERA_DICTIONARY)-$(LINDERA_VERSION).zip
MODEL_ZIP := .tmp/lindera-dependency-$(LINDERA_DICTIONARY)-$(LINDERA_VERSION).zip
DICTIONARY_DIR := .tmp/dictionaries/$(LINDERA_VERSION)
DICTIONARY_PATH := $(DICTIONARY_DIR)/lindera-$(LINDERA_DICTIONARY)
MODEL_PATH := $(DICTIONARY_DIR)/lindera-dependency-$(LINDERA_DICTIONARY)/dependency.model
TEST_CONFIG_FILE := .tmp/lindera-$(LINDERA_DICTIONARY)-$(LINDERA_VERSION).yml
PAIRS_CONFIG_FILE := .tmp/lindera-dependency-pairs-$(LINDERA_DICTIONARY)-$(LINDERA_VERSION).yml

# lindera.yml is the configuration for IPADIC, and lindera-unidic.yml the one for each UniDic.
RESOURCE_CONFIG_FILE := resources/lindera$(patsubst %,-%,$(filter-out ipadic,$(patsubst unidic-%,unidic,$(LINDERA_DICTIONARY)))).yml

$(DICTIONARY_ZIP) $(MODEL_ZIP):
	mkdir -p .tmp
	curl -fsSL -o $@.part https://github.com/lindera/lindera/releases/download/v$(LINDERA_VERSION)/$(notdir $@)
	mv $@.part $@

$(DICTIONARY_PATH)/metadata.json: $(DICTIONARY_ZIP)
	mkdir -p $(DICTIONARY_DIR)
	$(PYTHON) -m zipfile -e $< $(DICTIONARY_DIR)
	touch $@

$(MODEL_PATH): $(MODEL_ZIP)
	mkdir -p $(DICTIONARY_DIR)
	$(PYTHON) -m zipfile -e $< $(DICTIONARY_DIR)
	touch $@

$(TEST_CONFIG_FILE): $(RESOURCE_CONFIG_FILE) $(DICTIONARY_PATH)/metadata.json
	sed 's|^  dictionary: .*|  dictionary: "$(DICTIONARY_PATH)"|' $< > $@

$(PAIRS_CONFIG_FILE): $(DICTIONARY_PATH)/metadata.json $(MODEL_PATH)
	printf 'segmenter:\n  mode: "normal"\n  dictionary: "%s"\n  keep_whitespace: false\n\ntoken_filters:\n  - kind: "japanese_dependency"\n    args:\n      model: "%s"\n  - kind: "japanese_dependency_pair"\n    args:\n      form: "word"\n' "$(DICTIONARY_PATH)" "$(MODEL_PATH)" > $@

dictionary: $(TEST_CONFIG_FILE) $(PAIRS_CONFIG_FILE) ## Download the files that the tests or the examples need from the release of Lindera into .tmp, and write a configuration file for them

# build runs release, in a make of its own, as build of lindera-duckdb runs configure and release.
# make build FEATURES=embed-ipadic builds the extension with IPADIC inside.
build: ## Build the extension in release mode
	$(MAKE) release

# debug and release build the extension with the features in FEATURES, in target/debug and in
# target/release. release builds the cdylib alone, as the Release workflow does: with the rlib of
# crate-type in Cargo.toml in the same call of rustc, as cargo build has it, cargo leaves out the
# LTO of the release profile, without a warning.
debug: ## Build the extension in debug mode
	cargo build --features=$(FEATURES)

release: ## Build the extension in release mode, the last step of build
	cargo rustc --release --lib --crate-type cdylib --features=$(FEATURES)

# test runs the tests of the crate, and those of the library of the examples in Rust, which reads
# their documents and queries.
test: ## Run the tests of the Rust code, other than the end-to-end tests
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo test --locked --features=embed-cjk
	cargo test --manifest-path examples/rust/Cargo.toml --locked

# test-features runs the tests of the crate that need the features in TEST_FEATURES, and builds the
# extension with them, in debug mode. On that build, it runs the example of dependency pairs with
# IPADIC, and compares its output with the one in the code block between two markers of
# examples/rust/README.md, which awk prints; the example sets LINDERA_CONFIG_FILE itself, to its
# configuration for IPADIC. It then runs the test `dependency_pair_indexes` of e2e, which runs the
# statements and the query of the section "Index the pairs" of docs/src/guide/dependency_pairs.md,
# and compares the output with the one there. Last, it runs the tests of eval, the program of the
# page "Measuring the Weights" of the documentation, which builds only with IPADIC and the model
# of its dependency filter: one of them computes, on that build, the features of the documents of
# the example, and checks them against the outputs of the example and of the section. They run
# last, so that a change of the example or of the section fails first the checks above, whose diff
# shows it.
test-features: ## Run the tests and the checks that need the features of the dictionaries and the dependency filter
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo test --locked --features=$(TEST_FEATURES)
	$(MAKE) debug FEATURES=$(TEST_FEATURES)
	LINDERA_SQLITE_LIB_DIR=$(CURDIR)/target/debug cargo run --quiet --manifest-path examples/rust/Cargo.toml --bin dependency_pairs --features=$(EXAMPLES_FEATURES) > target/dependency_pairs.txt
	awk '/^<!-- the output of dependency_pairs -->$$/ { m = 1 } /^<!-- end of the output of dependency_pairs -->$$/ { m = 0 } m && /^```/ { f = !f; next } m && f' examples/rust/README.md | diff -u - target/dependency_pairs.txt
	LINDERA_SQLITE_LIB_DIR=$(CURDIR)/target/debug cargo test --manifest-path e2e/Cargo.toml --features=dependency-pair-indexes --test dependency_pair_indexes
	LINDERA_SQLITE_LIB_DIR=$(CURDIR)/target/debug cargo test --manifest-path eval/Cargo.toml

# test_debug and test_release run the tests of the package e2e on the extension that the last
# build left in target/debug and in target/release, with IPADIC and the model of the dependency
# filter from the files of dictionary, which they make when they are not there. An extension reads
# them whatever dictionaries it embeds, so any FEATURES will do. The tests read the paths of the
# configurations from the root of the repository.
TEST_CONFIG_FILES = LINDERA_CONFIG_FILE=$(TEST_CONFIG_FILE) LINDERA_DEPENDENCY_PAIRS_CONFIG_FILE=$(PAIRS_CONFIG_FILE)

test_debug: $(TEST_CONFIG_FILE) $(PAIRS_CONFIG_FILE) ## Run the end-to-end tests on the extension in debug mode, without building it
	$(TEST_CONFIG_FILES) LINDERA_SQLITE_LIB_DIR=$(CURDIR)/target/debug cargo test --manifest-path e2e/Cargo.toml

test_release: $(TEST_CONFIG_FILE) $(PAIRS_CONFIG_FILE) ## Run the end-to-end tests on the extension in release mode, without building it
	$(TEST_CONFIG_FILES) LINDERA_SQLITE_LIB_DIR=$(CURDIR)/target/release cargo test --manifest-path e2e/Cargo.toml

# e2e and e2e-release build the extension with the features in FEATURES, and run test_debug and
# test_release, each in a make of its own, one after the other, as those of lindera-duckdb do. Both
# then run TEST_IN_PROCESS, which links lindera-sqlite without its loadable extension into the
# process of the tests, with the bundled SQLite of rusqlite, and registers the tokenizer, which they
# make in code. Those tests run without the variables of the configuration, so that the tokenizer of
# a table can only be the registered one, and check that the variables are not set. They do not
# depend on the build of the extension: e2e-release has them for CI, which runs it on each platform.
TEST_IN_PROCESS = env -u LINDERA_CONFIG_FILE -u LINDERA_CONFIG_PATH cargo test --manifest-path e2e/Cargo.toml --features=in-process --no-fail-fast --test in_process --test in_process_auto_extension

e2e: ## Build the extension in debug mode, and run the end-to-end tests
	$(MAKE) debug
	$(MAKE) test_debug
	$(TEST_IN_PROCESS)

e2e-release: ## Build the extension in release mode, and run the end-to-end tests on it
	$(MAKE) release
	$(MAKE) test_release
	$(TEST_IN_PROCESS)

# wasm builds the extension for SQLite WASM, the official build of SQLite for the browser, with the
# features in FEATURES. emcc of Emscripten links the static library of the crate, without its
# loadable extension, into a side module: a module that takes its memory and the functions of SQLite
# from the module that loads it. With lindera_sqlite.js, which loads it, and the other files in
# wasm/, target/wasm is the package lindera-sqlite-wasm of npm, at the version of the crate.
WASM_TARGET := wasm32-unknown-emscripten
WASM_DIR := target/wasm

wasm: ## Build the extension for SQLite WASM
	cargo rustc --release --lib --crate-type staticlib --target $(WASM_TARGET) --locked --no-default-features --features="dependency $(FEATURES)"
	mkdir -p $(WASM_DIR)
	emcc target/$(WASM_TARGET)/release/liblindera_sqlite.a -o $(WASM_DIR)/lindera_sqlite.wasm -O3 -sSIDE_MODULE=2 -sEXPORTED_FUNCTIONS=_lindera_sqlite_wasm_init
	cp wasm/lindera_sqlite.js wasm/lindera_sqlite.d.ts wasm/README.md LICENSE $(WASM_DIR)
	cargo metadata --no-deps --format-version=1 | jq --slurpfile package wasm/package.json '.packages[] | select(.name == "lindera-sqlite") | $$package[0] + {version}' > $(WASM_DIR)/package.json
	test -s $(WASM_DIR)/package.json

# test-wasm runs the tests of examples/wasm in Chrome, with IPADIC from the files of dictionary. One
# of them compares the tokens with those of the native extension, which release builds.
test-wasm: $(DICTIONARY_PATH)/metadata.json $(MODEL_PATH) ## Build the extension for SQLite WASM, and test it and its example in Chrome
	$(MAKE) wasm
	$(MAKE) release
	npm ci --prefix examples/wasm
	LINDERA_TEST_ARCHIVE="$(DICTIONARY_ZIP)" LINDERA_TEST_DICTIONARY="$(DICTIONARY_PATH)" LINDERA_TEST_MODEL="$(MODEL_PATH)" npm test --prefix examples/wasm

bench: ## Run benchmarks
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo bench --features=embed-cjk

# tag reads the version once, in the shell, and stops when cargo or jq gives no version, rather
# than make the tag v.
tag: ## Make a new tag for the current version, which starts the Release workflow
	version=$$(cargo metadata --no-deps --format-version=1 | jq -r '.packages[] | select(.name == "lindera-sqlite") | .version') && \
	if [ -z "$$version" ]; then echo "tag: no version of lindera-sqlite in cargo metadata" >&2; exit 1; fi && \
	git tag "v$$version" && \
	git push origin "v$$version"

# help reads this Makefile only, and takes the width of the column of the names from the longest
# name in each section, so that the section of the targets of both repositories looks the same in
# both.
help: ## Show help
	@echo "Available targets:"
	@awk 'BEGIN { FS = ":.*## " } /^##@ / { head[++n] = substr($$0, 5); s = n; next } /^[a-zA-Z0-9_-]+:.*## / { name[++n] = $$1; desc[n] = $$2; sec[n] = s; if (length($$1) > w[s]) w[s] = length($$1) } END { for (i = 1; i <= n; i++) if (i in head) printf "\n%s:\n", head[i]; else printf "  %-" w[sec[i]] "s  %s\n", name[i], desc[i] }' $(firstword $(MAKEFILE_LIST))
