# `tokrim-lab` (Optional)

An optional, reproducible Docker environment for running `tkr` against **real** upstream CLI outputs (`golangci-lint`, `tofu`, `mvn`, `cmake`/`ninja`/`ctest`, `ruff`, `mypy`, `pytest`) without installing toolchains on your host machine or needing cloud credentials.

> **No mocks policy:** Capture real outputs with `tokrim-capture`, inspect them, and commit small redacted fixtures to `tests/fixtures/` so `cargo test --locked` stays 100% offline and under 1 second.
>
> **Cloud CLIs (`aws`, `gcloud`, `az`):** Intentionally excluded from this image (no cloud credentials inside Docker). Store small redacted JSON payloads in `tests/fixtures/` instead.

## Build & Capture Real Fixtures

```bash
docker build -t tokrim-lab scripts/bench/lab
docker run --rm -v "$PWD/tests/fixtures:/out" tokrim-lab tokrim-capture /out
```

## Running `tkr` Directly Inside `tokrim-lab`

`debian:bookworm-slim` ships glibc 2.36. A dynamically linked binary built on newer Linux hosts (e.g. glibc 2.39+) will fail with `GLIBC_2.39 not found`. Build a static `musl` binary first:

```bash
rustup target add x86_64-unknown-linux-musl
cargo build --release --locked --target x86_64-unknown-linux-musl
docker run --rm -it \
  -v "$PWD/target/x86_64-unknown-linux-musl/release/tkr:/usr/local/bin/tkr:ro" \
  tokrim-lab
```
