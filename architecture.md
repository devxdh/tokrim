# `dens` Architecture Specification (v0.1 — `gh` & HTTP)

## 1. Scope & Goals

`dens` is a zero-LLM, deterministic CLI output compactor written in Rust. For v0.1, it targets two high-bloat agent workflows:

1. **GitHub CLI (`gh`)**: `pr view`, `issue view`, `run view --log*`, `api`, and `--json` outputs.
2. **HTTP Web Searches & Fetches (`curl`)**: HTML web pages, search engine results, and JSON search API responses.

All compaction happens at the shell/process boundary with near-zero latency, preserving exit codes, `stderr`, and code blocks, while spilling large raw outputs to a user-isolated ephemeral file for instant local recovery.

---

## 2. Process Boundary & Dispatch

### 2.1 Invocation Modes

`dens` supports two equivalent invocation patterns:

- **PATH-shim / Symlink mode**: `dens` is symlinked as `gh` or `curl` earlier in `$PATH`. `argv[0]` identifies the target binary (`gh`, `curl`). [`find_upstream_binary`](file:///home/dev/projects/dens/src/runner.rs#L13-L31) locates the real binary in `$PATH` by canonicalizing candidates and skipping `current_exe()`.
- **Explicit wrapper mode**: `dens gh <args...>` or `dens curl <args...>`.

### 2.2 Bypass & Passthrough Rules

To remain transparent and safe, `dens` **bypasses compaction** (executing the upstream binary with inherited `stdin`/`stdout`/`stderr` or passing bytes untouched) when:

- `DENS_BYPASS=1` is set in the environment.
- `stdout` is redirected to a regular file (`libc::fstat(STDOUT_FILENO)` indicates `S_ISREG`) — prevents corrupting `curl url > page.html` or `gh api ... > data.json`.
  - _Note on Pipes_: AI agent tool runners capture `stdout` via pipes (`S_ISFIFO`). Therefore, `dens` **compacts on pipes by default** unless `DENS_BYPASS_PIPES=1` is set, or command flags indicate machine/binary output.
- **Tool-specific bypass flags**:
  - `gh`: `--jq`, `--template`, `-q`, `-t`, `auth`, `config`, `completion`, `browse`, `ssh-key`.
  - `curl`: `-o`, `--output`, `-O`, `--remote-name`, `-I`, `--head`, `-T`, `--upload-file`, `--version`, `--help`.
- **Binary / Non-UTF8 output**: If `std::str::from_utf8(&stdout)` fails, `dens` writes the raw bytes untouched.

### 2.3 Stream & Exit Code Semantics

- `stdin`: `Stdio::inherit()` (preserves interactive or piped input).
- `stderr`: Captured and forwarded verbatim to `stderr` (never compacted).
- `stdout`: Captured into `Vec<u8>` -> routed through `transformer` -> compacted bytes written to `stdout` (with optional spill pointer appended).
- **Exit status**: Propagated verbatim (`status.code()`, or `128 + signal` on Unix signal termination).

---

## 3. Module Architecture

Building on the existing crate layout in [src/lib.rs](file:///home/dev/projects/dens/src/lib.rs):

```text
src/
├── main.rs                 # Entrypoint, argv[0]/subcommand dispatch, bypass checks, exit code
├── lib.rs                  # Public module exports
├── runner.rs               # Upstream binary resolution & process execution (existing)
├── router.rs               # Classifies (tool, args, payload) -> ContentKind
├── spill.rs                # User-isolated raw log persistence & recovery pointer formatting
└── transformer/
    ├── mod.rs              # Transformer trait, TransformContext, CompactionStats
    ├── markdown.rs         # GitHub PR/Issue Markdown compactor
    ├── logs.rs             # CI / `gh run view --log` compactor
    ├── json.rs             # Structural JSON compactor (`gh api`, `--json`, search APIs)
    └── html.rs             # HTML-to-Markdown/text compactor (HTTP web searches & fetches)
```

### 3.1 Routing (`src/router.rs`)

The router inspects `(TargetTool, args, &stdout)` to select the deterministic pipeline:

| Tool   | Args / Heuristic                                       | Payload Sniff                                  | Pipeline                     |
| :----- | :----------------------------------------------------- | :--------------------------------------------- | :--------------------------- |
| `gh`   | `api`, or `--json` flag                                | Starts with `{` or `[`                         | `Json(JsonProfile::GitHub)`  |
| `gh`   | `run view` with `--log` / `--log-failed`               | Plain text / ANSI                              | `Logs`                       |
| `gh`   | `pr view`, `issue view`, `pr comment`, `issue comment` | Markdown / HTML                                | `Markdown`                   |
| `curl` | HTTP fetch / search API                                | Starts with `{` or `[`                         | `Json(JsonProfile::Generic)` |
| `curl` | HTTP fetch / web search                                | Contains `<!doctype`, `<html`, `<body`, `<div` | `Html`                       |
| Any    | Fallback / unrecognized                                | Valid UTF-8                                    | `Passthrough`                |

_(If `curl -i` / `--include` is used, `router` / `html` / `json` splits HTTP response headers from the body at `\r\n\r\n`, keeping status + key headers compact and transforming the body.)_

---

## 4. Transformer Pipelines (`src/transformer/`)

All transformers implement a shared trait:

```rust
pub struct TransformContext<'a> {
    pub tool: &'a str,
    pub args: &'a [String],
}

pub struct TransformResult {
    pub output: Vec<u8>,
    pub compacted: bool,
}

pub trait Transformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext) -> TransformResult;
}
```

### 4.1 `markdown.rs` — GitHub PR & Issue Compactor

Designed around a **single-pass fenced-code-block-aware scanner** (`memchr` + `aho-corasick`) so code blocks (` ``` ` / `~~~ `) are **never** modified:

1. **Strip inline binary/visual assets**: Remove `data:image/...;base64,...` URIs and inline `<svg>...</svg>` blocks.
2. **Strip bot telemetry & noise**: Remove HTML comments (`<!-- ... -->`), badge-only markdown/HTML image links (`[![...](https://img.shields.io/...)](...)`), and empty HTML table scaffolding.
3. **Unfold collapsible blocks**: Convert `<details><summary>Title</summary>Body</details>` into clean Markdown (`### Title\nBody`) so hidden review findings and stack traces remain visible.
4. **Normalize whitespace**: Collapse `\n{3,}` to `\n\n` and trim trailing spaces.

### 4.2 `logs.rs` — CI Log Compactor

1. **Strip ANSI escape sequences** (`\x1b[...m`) and carriage-return progress overwrites (`\r`).
2. **Strip repetitive prefixes**: Remove ISO-8601 timestamps (`YYYY-MM-DDTHH:MM:SS.nnnnnnnZ `) and redundant job/step prefixes on consecutive lines.
3. **Deduplicate consecutive noise**: Collapse repeated identical lines or progress lines (e.g. `Downloading... (x42)`).
4. **Preserve diagnostics**: Keep panic traces, compiler errors, assertion failures, and surrounding context intact.

### 4.3 `json.rs` — Structural JSON Compactor

Powered by `serde_json` (in-place `Value` walk):

1. **Prune empty/null fields**: Recursively remove keys whose values are `null`, `[]`, or `{}`.
2. **Profile-based noise key stripping**:
   - `JsonProfile::GitHub`: Strip boilerplate hypermedia/internal keys (`node_id`, `gravatar_id`, `followers_url`, `following_url`, `gists_url`, `starred_url`, `subscriptions_url`, `organizations_url`, `repos_url`, `events_url`, `received_events_url`, `hooks_url`, `issue_events_url`, `assignees_url`, `branches_url`, `tags_url`, `blobs_url`, `git_tags_url`, `git_refs_url`, `trees_url`, `statuses_url`, `languages_url`, `stargazers_url`, `contributors_url`, `subscribers_url`, `subscription_url`, `commits_url`, `git_commits_url`, `comments_url`, `issue_comment_url`, `contents_url`, `compare_url`, `merges_url`, `archive_url`, `downloads_url`, `issues_url`, `pulls_url`, `milestones_url`, `notifications_url`, `labels_url`, `releases_url`, `deployments_url`) while keeping `url`, `html_url`, `diff_url`, `patch_url`, and all domain fields.
   - `JsonProfile::Generic` (HTTP search APIs): Keep all non-empty semantic fields (`title`, `url`, `link`, `snippet`, `content`, `description`, `results`, etc.), stripping only nulls/empties and excessive whitespace inside string fields.
3. **Compact serialization**: Emit compact JSON (`serde_json::to_vec`) instead of pretty-printed multi-line JSON.
4. **Fallback**: If `serde_json::from_slice` fails, return raw bytes untouched.

### 4.4 `html.rs` — HTTP Web Search & Page Compactor

A fast, zero-DOM-allocation byte/tag scanner using `aho-corasick` and `memchr` (no `html5ever` or headless browser overhead):

1. **Drop non-content subtrees**: Skip `<script>`, `<style>`, `<noscript>`, `<svg>`, `<nav>`, `<footer>`, `<aside>`, `<iframe>`, and `<!-- ... -->` entirely.
2. **Preserve code**: Convert `<pre>...</pre>` and `<code>...</code>` to fenced/inline Markdown without mutating inner whitespace.
3. **Lightweight semantic conversion**:
   - `<h1>`–`<h6>` -> `# `–`###### `
   - `<a href="...">text</a>` -> `[text](href)` (dropping `javascript:` / empty `#` links)
   - `<li>` -> `- `
   - `<p>`, `<br>`, `<div>`, `<tr>` -> line breaks
4. **Entity decoding & whitespace collapse**: Decode common HTML entities (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`, `&nbsp;`) and collapse consecutive blank lines.

---

## 5. Spill-to-File Recovery (`src/spill.rs`)

When compaction reduces a sizable payload, `dens` persists the untouched raw `stdout` locally so agents can inspect details with `grep` or `head` without re-running network/API calls:

1. **Runtime directory**: `$XDG_RUNTIME_DIR/dens` (fallback: `/tmp/dens-<uid>` via `libc::getuid()`), created with mode `0700`.
2. **Spill threshold** (configurable via env):
   - Only spill if `raw_len >= 4096` bytes AND `saved_bytes >= 1024` bytes (default).
3. **Atomic-style unique naming**: `<tool>-<epoch_secs>-<fastrand_hex>.raw`, written with mode `0600`.
4. **One-line recovery pointer** appended to compacted `stdout`:
   ```text
   [dens: compacted 42.1KB -> 3.8KB (91% saved) | raw: /run/user/1000/dens/gh-1733837363-a1b2c3.raw]
   ```
5. **Opportunistic cleanup**: On spill write, delete `.raw` files in the spill directory older than 24 hours (`DENS_SPILL_TTL_SECS`).

---

## 6. Dependencies & Build Profile

The existing [Cargo.toml](file:///home/dev/projects/dens/Cargo.toml) already includes the exact core crates needed for this architecture (`aho-corasick`, `memchr`, `libc`, `fastrand`, `serde_json`) with `opt-level = 3`, `lto = "fat"`, `panic = "abort"`, and `strip = true` — requiring **zero new dependencies** to implement v0.1.
