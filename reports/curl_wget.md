# HTTP (`curl` & `wget`) Benchmark Report

**Updated:** 2026-12-22  
**Environment:** Linux (x86_64), `tkr 1.13.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `curl-doc` | `curl -sL https://docs.rs/memchr/latest/memchr/` | 26,444 B (~6,611 tok) | 26,445 B (0%) | 8,937 B (**66%**) |
| `curl-doc` | `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html` | 62,816 B (~15,704 tok) | 62,816 B (0%) | 20,655 B (**67%**) |
| `curl-web` | `curl -sL https://github.com/asyncapi/generator` | 380,639 B (~95,160 tok) | 380,635 B (0%) | 20,656 B (**94%**) |
| `curl-web` | `curl -sL -A tokrim-bench/0.1 'https://en.wikipedia.org/wiki/Rust_(programming_language)'` | 1,083,909 B (~270,978 tok) | 1,083,910 B (0%) | 11,729 B (**98%**) |
| `curl-api` | `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json` | 289,559 B (~72,390 tok) | 289,560 B (0%) | 19,767 B (**93%**) |
| `wget-doc` | `wget -qO- https://docs.rs/memchr/latest/memchr/` | 26,444 B (~6,611 tok) | 26,444 B (0%) | 8,937 B (**66%**) |
| `wget-api` | `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json` | 289,559 B (~72,390 tok) | 289,559 B (0%) | 19,767 B (**93%**) |

---

## Totals

- **All 7 targets**: Raw 2,159,370 B (~539,843 tok) → `tkr` 110,448 B (~27,612 tok) (**94.9%**) | `rtk` 2,159,369 B (~539,843 tok) (0.0%)

---

## Full AI Agent Run (Gemini API)

### HTTP Web Docs & JSON API Research (6 commands) (`curl_wget_web_api`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 44,821 (baseline) | 2 | 0 | 0 | 6 | 0.0% | 3/3 |
| `rtk` | 153,936 (**-243.4%**) | 7 | 0 | 0 | 6 | 0.0% | 3/3 |
| `tkr` | 35,646 (**20.5%**) | 2 | 0 | 0 | 0 | 90.8% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- HTML pages isolate `<main>` / `<article>` when present, strip `<script>`/`<style>`/`<nav>`/`<footer>`/`<aside>`/`<svg>`, and convert headings, lists, links, tables, and `<pre><code class="language-...">` blocks to Markdown.
- `crates.io` JSON (`~290 KB`) exceeds the `32 KB` default budget after pruning empty fields, so `tkr` structurally trims the `versions` array (`_tkr_truncated: true`), keeps `stdout` valid JSON, and writes the full raw JSON to a `.raw` file on disk.
