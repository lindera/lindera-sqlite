# The User-Agent of the request of publish to crates.io. Make expands these only in the recipe of
# publish, so that no other target runs curl, whoami or hostname.
USER_AGENT ?= $(shell curl --version | head -n1 | awk '{print $$1"/"$$2}')
USER ?= $(shell whoami)
HOSTNAME ?= $(shell hostname)

# make with no target lists the targets, as in lindera-duckdb.
.DEFAULT_GOAL := help

# The features of the tests of the IPADIC, UniDic and JUMAN configurations and of the dependency
# filter, which test-features runs and lint-features lints.
TEST_FEATURES := embed-ipadic,embed-unidic,embed-jumandic,embed-dependency-ipadic

# The features of the package e2e for its test `dependency_pair_indexes` and for its tests of
# lindera-sqlite in the process, which lint-e2e lints it with.
E2E_FEATURES := dependency-pair-indexes,in-process

# The features of the package of the examples in Rust for the Lindera of its example
# `dependency_pairs` with IPADIC, which check-dependency-pairs runs it with and lint-examples lints
# it with.
EXAMPLES_FEATURES := embed-ipadic,embed-dependency-ipadic

# The features that build builds the extension with: embed-cjk, as the archive lindera-sqlite of a
# release, by default. "Build extension" in README.md lists the dictionaries of the others.
FEATURES ?= embed-cjk

# The dictionary that dependency-pairs runs the example `dependency_pairs` with: ipadic or unidic.
DICTIONARY ?= ipadic

# The directory of the built extension that check-dependency-pairs runs the example with.
LINDERA_SQLITE_LIB_DIR ?= $(CURDIR)/target/debug

# Every target is phony: make would take a file or a directory of the same name, such as e2e, for
# an up-to-date target.
.PHONY: clean format check-format lint check-docs build test e2e e2e-release tag help \
	lint-features lint-e2e lint-examples lint-in-process test-features test-examples e2e-in-process \
	dependency-pairs check-dependency-pairs check-dependency-pair-indexes bench publish

# The root, which is lindera-sqlite, and e2e, examples/rust and eval are packages of their own, each
# with a Cargo.lock and a target directory of its own. The lint and the test targets of the two
# packages that use no other package of the repository by path, the root and examples/rust, run
# cargo with --locked, as lint, check-docs and test of lindera-duckdb do: they build with the
# versions in Cargo.lock, and stop rather than update it when Cargo.toml needs other versions. e2e
# and eval use the root or examples/rust by path, and their Cargo.lock goes out of date when the
# dependencies of those change, so their targets run cargo without --locked.

# help lists the targets in sections. The text after ## on the line of a target is what help shows
# for it, under the section that the last line starting with ##@ names.

#############################################
### Targets of both lindera-duckdb and lindera-sqlite
#############################################

# These targets have the names, the descriptions and the options of the targets of lindera-duckdb,
# but for the names DuckDB and SQLite. Their commands are those that the SQLite extension needs.

##@ Targets of both lindera-duckdb and lindera-sqlite

# clean, format and check-format run cargo on each of the four packages. --all adds no package to
# the root, which has no dependency by path.
clean: ## Remove the outputs of the build
	cargo clean
	cargo clean --manifest-path e2e/Cargo.toml
	cargo clean --manifest-path examples/rust/Cargo.toml
	cargo clean --manifest-path eval/Cargo.toml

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

lint: ## Run clippy on all targets, with warnings as errors
	cargo clippy --all-targets --locked --features=embed-cjk -- -D warnings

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

# build builds the extension in target/release with the features in FEATURES, embed-cjk by
# default, as the archive lindera-sqlite of a release: make build FEATURES=embed-ipadic builds it
# with IPADIC alone.
build: ## Build the extension in release mode
	cargo build --release --features=$(FEATURES)

test: ## Run the tests of the crate
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo test --locked --features=embed-cjk

# e2e and e2e-release build the extension with embed-cjk, in target/debug and in target/release,
# and run the tests of the package e2e on it, with the configuration in resources/lindera.yml.
e2e: ## Build the extension in debug mode, load it into SQLite, and run the end-to-end tests
	cargo build --features=embed-cjk
	LINDERA_CONFIG_FILE=$(CURDIR)/resources/lindera.yml LINDERA_SQLITE_LIB_DIR=$(CURDIR)/target/debug cargo test --manifest-path e2e/Cargo.toml

e2e-release: ## Build the extension in release mode, load it into SQLite, and run the end-to-end tests
	cargo build --release --features=embed-cjk
	LINDERA_CONFIG_FILE=$(CURDIR)/resources/lindera.yml LINDERA_SQLITE_LIB_DIR=$(CURDIR)/target/release cargo test --manifest-path e2e/Cargo.toml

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

#############################################
### Targets of lindera-sqlite only
#############################################

# lindera-duckdb has nothing for these targets to work on: features, examples, a build that links
# into an application, benchmarks, or a crate to publish.

##@ Targets of lindera-sqlite only

lint-features: ## Run clippy on all targets with the features of test-features, with warnings as errors
	cargo clippy --all-targets --locked --features=$(TEST_FEATURES) -- -D warnings

lint-e2e: ## Run clippy on all targets of the package e2e, with warnings as errors
	cargo clippy --manifest-path e2e/Cargo.toml --all-targets --features=$(E2E_FEATURES) -- -D warnings

lint-examples: ## Run clippy on all targets of the examples in Rust, with warnings as errors
	cargo clippy --manifest-path examples/rust/Cargo.toml --all-targets --locked --features=$(EXAMPLES_FEATURES) -- -D warnings

lint-in-process: ## Run clippy on all targets without the loadable extension (no default features), with warnings as errors
	cargo clippy --all-targets --locked --no-default-features --features=embed-ipadic -- -D warnings

test-features: ## Run the tests of the IPADIC, UniDic and JUMAN configurations and the dependency filter
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo test --locked --features=$(TEST_FEATURES)

test-examples: ## Run the tests of the library of the examples in Rust
	cargo test --manifest-path examples/rust/Cargo.toml --locked

# The tests link lindera-sqlite without its loadable extension into their process, with the
# bundled SQLite of rusqlite, and register the tokenizer, which they make in code. They run without
# the variables of the configuration, so that the tokenizer of a table can only be the registered
# one, and check that the variables are not set.
e2e-in-process: ## Link lindera-sqlite into the process, register the tokenizer on SQLite, and test it
	env -u LINDERA_CONFIG_FILE -u LINDERA_CONFIG_PATH cargo test --manifest-path e2e/Cargo.toml --features=in-process --no-fail-fast --test in_process --test in_process_auto_extension

dependency-pairs: ## Build the extension and run the example of search with dependency pairs (DICTIONARY=ipadic or unidic)
	cargo build --features=embed-$(DICTIONARY)
	LINDERA_SQLITE_LIB_DIR=$(CURDIR)/target/debug cargo run --manifest-path examples/rust/Cargo.toml --bin dependency_pairs --features=embed-$(DICTIONARY),embed-dependency-$(DICTIONARY) -- $(DICTIONARY)

# examples/rust/README.md shows the output of the example with IPADIC in the code block between two
# markers, which awk prints. The extension has to be built with IPADIC already, in
# LINDERA_SQLITE_LIB_DIR.
check-dependency-pairs: ## Compare the output of the example of dependency pairs, with IPADIC, with examples/rust/README.md
	LINDERA_SQLITE_LIB_DIR=$(LINDERA_SQLITE_LIB_DIR) cargo run --quiet --manifest-path examples/rust/Cargo.toml --bin dependency_pairs --features=$(EXAMPLES_FEATURES) > target/dependency_pairs.txt
	awk '/^<!-- the output of dependency_pairs -->$$/ { m = 1 } /^<!-- end of the output of dependency_pairs -->$$/ { m = 0 } m && /^```/ { f = !f; next } m && f' examples/rust/README.md | diff -u - target/dependency_pairs.txt

# The test runs the statements and the query of the section "Index dependency pairs" of README.md,
# and compares the output with the one the section shows. The extension has to be built with
# IPADIC and the dependency filter already, in LINDERA_SQLITE_LIB_DIR.
check-dependency-pair-indexes: ## Run the statements and the query of "Index dependency pairs" in README.md, and compare the output
	LINDERA_SQLITE_LIB_DIR=$(LINDERA_SQLITE_LIB_DIR) cargo test --manifest-path e2e/Cargo.toml --features=dependency-pair-indexes --test dependency_pair_indexes

bench: ## Run benchmarks
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo bench --features=embed-cjk

# publish reads the version and asks crates.io in the shell, when it runs, as PUBLISH_CRATE in the
# Makefile of lindera does, and publishes unless crates.io has that version exactly. The Release
# workflow publishes the crate of a release: this target is for publishing by hand.
publish: ## Publish the crate to crates.io, unless it has the version already
	version=$$(cargo metadata --no-deps --format-version=1 | jq -r '.packages[] | select(.name == "lindera-sqlite") | .version') && \
	if [ -z "$$version" ]; then echo "publish: no version of lindera-sqlite in cargo metadata" >&2; exit 1; fi && \
	if [ -z "$$(curl -s -XGET -H "User-Agent: $(USER_AGENT) ($(USER)@$(HOSTNAME))" https://crates.io/api/v1/crates/lindera-sqlite | jq -r --arg version "$$version" '.versions[].num | select(. == $$version)')" ]; then \
		cargo package && cargo publish; \
	else \
		echo "lindera-sqlite $$version is published already"; \
	fi
