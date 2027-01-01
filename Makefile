.PHONY: help check fmt lint test test-bench build bench eval eval-resume prompt-eval nap sync-reports verify-reports audit

TOOL ?=
RUNS ?= 1
PARALLEL ?=
TKR := ./target/release/tkr

help: ## Show available developer commands
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-16s %s\n", $$1, $$2}'

fmt: ## Check Rust formatting (CI default Tall layout)
	cargo fmt --all -- --config fn_params_layout=Tall --check

lint: ## Run clippy with warnings as errors
	cargo clippy --all-targets --locked -- -D warnings

test: ## Run offline Rust unit and integration tests
	cargo test --locked

test-bench: ## Run offline unit tests for benchmark scripts
	python3 -m unittest discover -s scripts/bench -p "test_*.py" -v

check: fmt lint test test-bench verify-reports ## Run all local CI checks
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
	sh -n install.sh && bash -n install.sh

build: ## Build release binary at target/release/tkr
	cargo build --release --locked

bench: build ## Run deterministic benchmarks (optional TOOL=<id>) and sync REPORT.md
	python3 scripts/bench/run.py $(if $(TOOL),--tool $(TOOL),)
	python3 scripts/bench/sync_reports.py

eval: build ## Run fresh agent_eval (uses .env multi-key pool; optional TOOL=<id> RUNS=<n> PARALLEL=1)
	python3 scripts/bench/agent_eval.py --runs $(RUNS) $(if $(PARALLEL),--parallel-modes,) $(if $(TOOL),--tool $(TOOL),)
	python3 scripts/bench/sync_reports.py

eval-resume: build ## Resume agent_eval from saved checkpoints (optional TOOL=<id> RUNS=<n> PARALLEL=1)
	python3 scripts/bench/agent_eval.py --resume --runs $(RUNS) $(if $(PARALLEL),--parallel-modes,) $(if $(TOOL),--tool $(TOOL),)
	python3 scripts/bench/sync_reports.py

nap: build ## Run CoACT Next-Action Preservation (NAP) gate against Gemini API and sync reports
	python3 scripts/bench/nap_eval.py
	python3 scripts/bench/sync_reports.py

prompt-eval: build ## Run unconstrained raw vs prompt_only vs tkr eval (RUNS=3 PARALLEL=1) and sync reports
	python3 scripts/bench/prompt_baseline_eval.py --runs $(RUNS) $(if $(PARALLEL),--parallel-modes,) $(if $(TOOL),--task $(TOOL),)
	python3 scripts/bench/sync_reports.py

sync-reports: ## Update HTML marker blocks in REPORT.md from saved JSON results
	python3 scripts/bench/sync_reports.py

verify-reports: ## Check that REPORT.md marker blocks match saved JSON results
	python3 scripts/bench/sync_reports.py --check

audit: build ## Run read-only tkr audit on this repo
	$(TKR) audit
