#!/usr/bin/env bash
set -euo pipefail

OUT="${1:-/out}"
mkdir -p "$OUT"

echo "[lab] capturing golangci-lint..."
(cd /lab/golint && golangci-lint run > "$OUT/golangci_lint_run.txt" 2>&1 || true)

echo "[lab] capturing tofu plan..."
(cd /lab/tf && tofu plan -no-color > "$OUT/tofu_plan.txt" 2>&1 || true)

echo "[lab] capturing ninja + ctest..."
(cd /lab/cpp && ninja -C build -t clean >/dev/null && ninja -C build > "$OUT/ninja_build.txt" 2>&1 || true)
(cd /lab/cpp && ctest --test-dir build --output-on-failure > "$OUT/ctest_run.txt" 2>&1 || true)
(cd /lab/cpp && ctest --test-dir build -V > "$OUT/ctest_verbose.txt" 2>&1 || true)

echo "[lab] capturing ruff + mypy..."
(cd /lab/py && ruff check . > "$OUT/ruff_check.txt" 2>&1 || true)
(cd /lab/py && mypy app.py > "$OUT/mypy_check.txt" 2>&1 || true)

echo "[lab] done -> $OUT"
ls -lh "$OUT"
