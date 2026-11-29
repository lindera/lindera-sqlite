LINDERA_SQLITE_VERSION ?= $(shell cargo metadata --no-deps --format-version=1 | jq -r '.packages[] | select(.name=="lindera-sqlite") | .version')

USER_AGENT ?= $(shell curl --version | head -n1 | awk '{print $1"/"$2}')
USER ?= $(shell whoami)
HOSTNAME ?= $(shell hostname)

.DEFAULT_GOAL := help

clean: ## Clean the project
	cargo clean

format: ## Format the code
	cargo fmt
	cargo fmt --manifest-path e2e/Cargo.toml

lint: ## Run linter
	cargo clippy --features=embed-cjk

build: ## Build the project
	cargo build --release --features=embed-cjk

test: ## Run tests
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo test --features=embed-cjk

test-features: ## Run the tests of the IPADIC, UniDic and JUMAN configurations and the dependency filter
	LINDERA_CONFIG_FILE=./resources/lindera.yml cargo test --features=embed-ipadic,embed-unidic,embed-jumandic,embed-dependency-ipadic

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
