# HTTP (`curl` & `wget`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.24.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `curl-doc` | `curl -sL https://docs.rs/memchr/latest/memchr/` | 26,444 B (~6,611 tok) | 26,445 B (0%) | 8,873 B (**66%**) |
| `curl-doc` | `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html` | 62,816 B (~15,704 tok) | 62,816 B (0%) | 20,652 B (**67%**) |
| `curl-web` | `curl -sL https://github.com/asyncapi/generator` | 380,428 B (~95,107 tok) | 380,420 B (0%) | 20,653 B (**94%**) |
| `curl-web` | `curl -sL -A tokrim-bench/0.1 'https://en.wikipedia.org/wiki/Rust_(programming_language)'` | 1,084,063 B (~271,016 tok) | 1,084,064 B (0%) | 11,726 B (**98%**) |
| `curl-api` | `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json` | 311,142 B (~77,786 tok) | 311,143 B (0%) | 18,896 B (**93%**) |
| `wget-doc` | `wget -qO- https://docs.rs/memchr/latest/memchr/` | 26,444 B (~6,611 tok) | 26,444 B (0%) | 8,873 B (**66%**) |
| `wget-api` | `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json` | 311,142 B (~77,786 tok) | 311,142 B (0%) | 18,896 B (**93%**) |

---

## Totals

- **All 7 targets**: Raw 2,202,479 B (~550,620 tok) → `tkr` 108,569 B (~27,143 tok) (**95.1%**) | `rtk` 2,202,474 B (~550,619 tok) (0.0%)



---

## Notes

- HTML pages isolate `<main>` / `<article>` when present, strip `<script>`/`<style>`/`<nav>`/`<footer>`/`<aside>`/`<svg>`, and convert headings, lists, links, tables, and `<pre><code class="language-...">` blocks to Markdown.
- `crates.io` JSON (`~290 KB`) exceeds the `32 KB` default budget after pruning empty fields, so `tkr` structurally trims the `versions` array (`_tkr_truncated: true`), keeps `stdout` valid JSON, and writes the full raw JSON to a `.raw` file on disk.
