# HTTP (`curl` & `wget`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.1`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `curl-doc` | `curl -sL https://docs.rs/memchr/latest/memchr/` | 26,444 B (~6,611 tok) | 26,445 B (0%) | 8,931 B (**66%**) |
| `curl-doc` | `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html` | 62,897 B (~15,725 tok) | 62,897 B (0%) | 6,342 B (**89%**) |
| `curl-web` | `curl -sL https://github.com/asyncapi/generator` | 380,460 B (~95,115 tok) | 380,459 B (0%) | 6,343 B (**98%**) |
| `curl-web` | `curl -sL -A tokrim-bench/0.1 'https://en.wikipedia.org/wiki/Rust_(programming_language)'` | 1,086,889 B (~271,723 tok) | 1,086,890 B (0%) | 4,584 B (**99%**) |
| `curl-api` | `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json` | 311,142 B (~77,786 tok) | 311,143 B (0%) | 6,135 B (**98%**) |
| `wget-doc` | `wget -qO- https://docs.rs/memchr/latest/memchr/` | 26,444 B (~6,611 tok) | 26,444 B (0%) | 8,931 B (**66%**) |
| `wget-api` | `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json` | 311,142 B (~77,786 tok) | 311,142 B (0%) | 6,135 B (**98%**) |

---

## Totals

- **All 7 targets**: Raw 2,205,418 B (~551,355 tok) → `tkr` 47,401 B (~11,851 tok) (**97.9%**) | `rtk` 2,205,420 B (~551,355 tok) (-0.0%)

---

## Full AI Agent Run (Gemini API)

### HTTP Web Docs & JSON API Research (6 commands) (`curl_wget_web_api`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 44,641 (baseline) | 2 | 0 | 0 | 6 | 0.0% | 3/3 |
| `rtk` | 153,475 (**-243.8%**) | 7 | 0 | 0 | 6 | 0.0% | 3/3 |
| `tkr` | 17,221 (**61.4%**) | 2 | 0 | 0 | 0 | 96.1% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- HTML pages isolate `<main>` / `<article>` when present, strip `<script>`/`<style>`/`<nav>`/`<footer>`/`<aside>`/`<svg>`, and convert headings, lists, links, tables, and `<pre><code class="language-...">` blocks to Markdown.
- `crates.io` JSON (`~290 KB`) exceeds the `32 KB` default budget after pruning empty fields, so `tkr` structurally trims the `versions` array (`_tkr_truncated: true`), keeps `stdout` valid JSON, and writes the full raw JSON to a `.raw` file on disk.
