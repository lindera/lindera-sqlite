LINDERA_SQLITE_VERSION ?= $(shell cargo metadata --no-deps --format-version=1 | jq -r '.packages[] | select(.name=="lindera-sqlite") | .version')

USER_AGENT ?= $(shell curl --version | head -n1 | awk '{print $1"/"$2}')
USER ?= $(shell whoami)
HOSTNAME ?= $(shell hostname)

.DEFAULT_GOAL := help

# The features of the tests of the IPADIC, UniDic and JUMAN configurations and of the dependency
# filter, which test-features runs and lint-features lints.
TEST_FEATURES := embed-ipadic,embed-unidic,embed-jumandic,embed-dependency-ipadic

clean: ## Clean the project
	cargo clean

format: ## Format the code
	cargo fmt
	cargo fmt --manifest-path e2e/Cargo.toml

lint: ## Run clippy on all targets, with warnings as errors
	cargo clippy --all-targets --features=embed-cjk -- -D warnings

lint-features: ## Run clippy on all targets with the features of test-features, with warnings as errors
	cargo clippy --all-targets --features=$(TEST_FEATURES) -- -D warnings

# rustdoc runs twice. The first pass documents the public items only, as docs.rs publishes them,
# and fails on a public item that links to a private one. The second adds the private items, whose
# documentation the first does not read. Both with the default features, which docs.rs builds the
# crate with.
check-docs: ## Check the documentation with rustdoc, with warnings as errors
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items

build: ## Build the project
	cargo build --release --features=embed-cjk

test: ## Run tests
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo test --features=embed-cjk

test-features: ## Run the tests of the IPADIC, UniDic and JUMAN configurations and the dependency filter
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo test --features=$(TEST_FEATURES)

# Without this, make takes the directory of the same name for an up-to-date target.
.PHONY: e2e
e2e: ## Load the extension into SQLite and test it
	cargo build --features=embed-cjk
	LINDERA_CONFIG_FILE=$(CURDIR)/resources/lindera.yml LINDERA_SQLITE_LIB_DIR=$(CURDIR)/target/debug cargo test --manifest-path e2e/Cargo.toml

bench: ## Run benchmarks
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo bench --features=embed-cjk

tag: ## Make a new tag for the current version
	git tag v$(LINDERA_SQLITE_VERSION)
	git push origin v$(LINDERA_SQLITE_VERSION)

publish: ## Publish the crate to crates.io
ifeq ($(shell curl -s -XGET -H "User-Agent: $(USER_AGENT) ($(USER)@$(HOSTNAME))" https://crates.io/api/v1/crates/lindera-sqlite | jq -r '.versions[].num' | grep $(LINDERA_SQLITE_VERSION)),)
	(cargo package && cargo publish)
endif

help: ## Show help
	@echo "Available targets:"
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-15s %s\n", $$1, $$2}'
