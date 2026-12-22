//! Rule templates, HTML-tagged block helpers, and Antigravity plugin rule writer.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::hooks;

pub(super) const RULE_BLOCK: &str = "\
- **TKR for GitHub, GitLab, Kubernetes, Docker, Git, Pytest, Cargo, JS/TS Tools & HTTP:** Prefix `gh` (`pr`, `issue`, `run`, `workflow`, `release`, `repo`, `search`, `cache`, `label`, `status`, `gist list`, `api`), `glab` (`mr`, `issue`, `ci`, `release`, `repo`, `label`, `api`), `kubectl` (`get`, `describe`, `logs`, `events`, `top`, `explain`, `rollout`, `api-resources`), `docker` (`ps`, `images`, `logs`, `inspect`, `compose logs/ps`, `info`, `stats --no-stream`), `git` (`diff`, `show`, `log`, `status`, `branch`, `stash list/show`), `pytest`, `ruff` (`check`, `format --check`), `mypy`, `pip`/`pip3` (`list`, `install`), `uv` (`sync`, `pip list/install/check`), `cargo` (`test`, `build`, `check`, `clippy`, `doc`, `bench`, `fmt --check`), `go` (`test`, `build`, `vet`, `doc`), `golangci-lint`, `terraform`/`tofu` (`plan`, `validate`, `show`, `output`), `aws`/`gcloud`/`az` (read-only JSON), `mvn`/`gradle` (`test`, `compile`, `check`, `build`, `assemble*`, `lint*`, `test*UnitTest`), `ctest`, `make`, `ninja`, `vitest`, `jest`, `playwright test`, `bun` (`test`, `run`, `build`, `audit`, `outdated`, `install`), `bunx`, `node --test`, `tsc`, `eslint`, `oxlint`, `biome`, `prettier --check`, `oxfmt --check`, `npm`/`pnpm`/`yarn` (`test`, `run`, `audit`, `outdated`, `install`), `npx`, `vite build`, `esbuild`, `next` (`build`, `lint`, `info`), `rg`, `grep`, `find`, `ls`, `tree`, `curl`, and `wget` with `tkr` instead of `rtk` or bare commands (`tkr gh ...`, `tkr cargo ...`, `tkr npm test`, `tkr npx tsc --noEmit`, `tkr oxlint`, `tkr vite build`, `tkr curl ...`). Skip `tkr` when you already filter with `--jq`, `--template`, `-o jsonpath`, or pipes (`| jq`, `| grep`), and never chain `rtk` and `tkr` together.\n\
- **Read Web & API Output via `stdout`:** When fetching a web page or JSON API to read it, run `tkr curl -sL <url>` or `tkr wget -qO- <url>` directly to `stdout` — do **not** redirect `> file.html` (which bypasses `tkr` compaction and forces extra `grep` turns).\n\
- **TKR Pipe for Scripts:** When a Python/Node script or command prints large raw JSON, HTML, diffs, or logs, pipe it through `| tkr pipe`.\n\
- **TKR Raw-First Recovery (Mandatory):** Never re-run a command to get uncompacted output. When `tkr` prints `[tkr: compacted ... | raw: /path/to/file.raw]` and a needed detail is missing from the compacted output, **always `grep` or read that `.raw` file first**. Only run a new or follow-up command if the information is confirmed absent from the `.raw` file.\n";

/// Compact rule block used when a native hook or plugin already rewrites commands automatically.
/// Saves ~150-250 system prompt tokens per turn by omitting the 40-tool prefix list.
pub const SLIM_RULE_BLOCK: &str = "\
- **TKR Auto-Hook Active:** Supported commands are rewritten to `tkr` automatically. For large raw output from custom scripts, pipe through `| tkr pipe`. When fetching web/API content to read, prefer `stdout` over `> file.html`.\n\
- **TKR Raw-First Recovery (Mandatory):** Never re-run a command to get uncompacted output. When `tkr` prints `[tkr: compacted ... | raw: /path/to/file.raw]` and a needed detail is missing from the compacted output, **always `grep` or read that `.raw` file first**. Only run a new or follow-up command if the information is confirmed absent from the `.raw` file.\n";

pub(super) const HEADER: &str = "## Token-Saving CLI & Web Rules\n";

pub(super) const CODE_MODE_HEADER: &str = "\n## Code Mode (Max Token Efficiency)\n";

pub(super) const CODE_MODE_BLOCK: &str = "\
- **Scripted Batching Over Multi-Turn Loops:** When inspecting, transforming, or aggregating data across multiple files, endpoints, or PRs, write a single short script (piped through `| tkr pipe` if large) that filters and prints only the distilled summary—avoid sequential round-trip tool calls.\n\
- **Targeted Reads Only:** Search for symbols first (e.g. `rg -n`), then read only the needed line range instead of dumping entire large files.\n\
- **Batch Independent Calls:** Issue independent file reads and shell commands in parallel in a single turn.\n\
- **Targeted Tests:** Run single test files or filtered test flags (`cargo test <name>`, `go test -run <name>`) so passing test logs don't flood context.\n";

/// HTML comment tag wrapping `tkr` rules for safe in-place updates and removal.
pub const TOKRIM_TAG: &str = "tokrim";

/// HTML comment tag wrapping optional `Code Mode` rules for safe in-place updates and removal.
pub const CODEMODE_TAG: &str = "tokrim-codemode";

/// Antigravity native plugin directory under `$HOME`.
pub(super) const AGY_PLUGIN_REL_DIR: &str = ".gemini/config/plugins/tokrim";

/// Legacy shared `GEMINI.md` path (cleaned up on Antigravity migration, never overwritten).
pub(super) const AGY_GEMINI_REL_PATH: &str = ".gemini/GEMINI.md";

/// Legacy Antigravity nested `GEMINI.md` path (cleaned up on migration, never overwritten).
pub(super) const AGY_LEGACY_REL_PATH: &str = ".gemini/antigravity/GEMINI.md";

/// Result of applying `tkr` rules or hooks to a config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitOutcome {
    Created(PathBuf),
    Appended(PathBuf),
    Updated(PathBuf),
    Removed(PathBuf),
    AlreadyPresent(PathBuf),
    WouldModify(PathBuf),
}

/// Writes Antigravity's native plugin `rules/AGENTS.md` (plain Markdown, no HTML tags needed)
/// and ensures `plugin.json` exists with the current version and tool description.
/// Cleans up legacy tagged `tokrim` blocks from `~/.gemini/GEMINI.md` and
/// `~/.gemini/antigravity/GEMINI.md` when not in `dry_run`.
pub(super) fn apply_agy_plugin_rules(
    home: &Path,
    add_code_mode: bool,
    slim: bool,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    let plugin_dir = home.join(AGY_PLUGIN_REL_DIR);
    let rules_path = plugin_dir.join("rules").join("AGENTS.md");
    let existing = fs::read_to_string(&rules_path).unwrap_or_default();

    let keep_code_mode = add_code_mode || existing.contains(CODE_MODE_HEADER.trim());
    let rule_body = if slim { SLIM_RULE_BLOCK } else { RULE_BLOCK };
    let mut desired = format!("{HEADER}{rule_body}");
    if keep_code_mode {
        desired.push_str(CODE_MODE_HEADER);
        desired.push_str(CODE_MODE_BLOCK);
    }

    let legacy_has_tags = [AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH]
        .iter()
        .any(|rel| {
            let p = home.join(rel);
            fs::read_to_string(&p)
                .map(|c| {
                    find_tagged_block(&c, TOKRIM_TAG).is_some()
                        || (add_code_mode && find_tagged_block(&c, CODEMODE_TAG).is_some())
                })
                .unwrap_or(false)
        });

    let rules_up_to_date = rules_path.exists() && existing == desired;
    let manifest_up_to_date = fs::read_to_string(plugin_dir.join("plugin.json"))
        .map(|c| {
            c.contains(&format!("\"version\": \"{}\"", env!("CARGO_PKG_VERSION")))
                && c.contains("cargo")
        })
        .unwrap_or(false);

    if rules_up_to_date && manifest_up_to_date && !legacy_has_tags {
        return Ok(InitOutcome::AlreadyPresent(rules_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(rules_path));
    }

    let outcome = if !rules_path.exists() {
        InitOutcome::Created(rules_path.clone())
    } else {
        InitOutcome::Updated(rules_path.clone())
    };

    hooks::write_agy_plugin_manifest(&plugin_dir)?;
    write_file_atomic(&rules_path, desired.as_bytes())?;

    // Migrate away from legacy HTML-tagged blocks in shared GEMINI.md files.
    for rel in [AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH] {
        let legacy = home.join(rel);
        if legacy.exists()
            && let Err(e) = remove_tagged_rules_from_file(&legacy, false)
        {
            eprintln!(
                "tkr init: warning: failed to clean legacy tags in {}: {}",
                legacy.display(),
                e
            );
        }
    }

    Ok(outcome)
}

/// Atomically writes `bytes` to `path` via a sibling temp file + rename.
pub(super) fn write_file_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("tokrim"),
        fastrand::u64(..)
    );
    let tmp_path = path.with_file_name(tmp_name);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)?;
    if let Err(e) = file.write_all(bytes) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    drop(file);
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

/// Idempotently creates, appends, or upgrades tagged `tkr` rules in any Markdown file (e.g. `./AGENTS.md`).
/// Never overwrites unrelated content or untagged legacy user edits.
pub fn apply_to_file(path: &Path, is_cursor_mdc: bool, dry_run: bool) -> io::Result<InitOutcome> {
    apply_to_file_with_block(path, RULE_BLOCK, is_cursor_mdc, dry_run)
}

/// Applies either the full or slim tagged `tkr` rule block to `path`.
pub(super) fn apply_to_file_with_block(
    path: &Path,
    rule_block: &str,
    is_cursor_mdc: bool,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    apply_tagged_section_to_file(
        path,
        TOKRIM_TAG,
        HEADER,
        rule_block,
        "tkr gh",
        is_cursor_mdc,
        dry_run,
    )
}

/// Wraps a Markdown header + rule block in versioned HTML comment delimiters.
pub fn wrap_tagged_block(tag: &str, header: &str, block: &str) -> String {
    let body = header.trim_start_matches('\n');
    format!(
        "<!-- {tag}:start version={ver} -->\n{body}{block}<!-- {tag}:end -->\n",
        ver = env!("CARGO_PKG_VERSION")
    )
}

/// Finds `<!-- <tag>:start ... -->` through `<!-- <tag>:end -->` in `content`,
/// ignoring markers inside fenced Markdown code blocks.
/// Returns `(start_byte, end_byte_exclusive, optional_version)`.
pub fn find_tagged_block(content: &str, tag: &str) -> Option<(usize, usize, Option<String>)> {
    let start_prefix = format!("<!-- {tag}:start");
    let end_marker = format!("<!-- {tag}:end -->");

    let mut offset = 0usize;
    let mut fence: Option<(char, usize)> = None;
    let mut found_start: Option<(usize, Option<String>)> = None;

    for raw_line in content.split_inclusive('\n') {
        let line_no_eol = raw_line.trim_end_matches(['\r', '\n']);
        let trimmed = line_no_eol.trim_start();
        if let Some((fc, flen)) = fence {
            let close_len = trimmed.chars().take_while(|&c| c == fc).count();
            if close_len >= flen && trimmed[close_len..].trim().is_empty() {
                fence = None;
            }
            offset += raw_line.len();
            continue;
        }
        let first_ch = trimmed.chars().next();
        if matches!(first_ch, Some('`' | '~')) {
            let fc = first_ch.unwrap();
            let flen = trimmed.chars().take_while(|&c| c == fc).count();
            if flen >= 3 {
                fence = Some((fc, flen));
                offset += raw_line.len();
                continue;
            }
        }

        if let Some((start_idx, version)) = &found_start {
            if let Some(end_rel) = raw_line.find(&end_marker) {
                let mut end_idx = offset + end_rel + end_marker.len();
                if content[end_idx..].starts_with('\r') {
                    end_idx += 1;
                }
                if content[end_idx..].starts_with('\n') {
                    end_idx += 1;
                }
                return Some((*start_idx, end_idx, version.clone()));
            }
        } else if let Some(s_rel) = raw_line.find(&start_prefix) {
            let start_idx = offset + s_rel;
            let after_prefix = &raw_line[s_rel + start_prefix.len()..];
            if let Some(open_end_rel) = after_prefix.find("-->") {
                let header_attrs = after_prefix[..open_end_rel].trim();
                let version = header_attrs
                    .split_whitespace()
                    .find_map(|tok| tok.strip_prefix("version="))
                    .map(str::to_string);
                found_start = Some((start_idx, version));
            }
        }
        offset += raw_line.len();
    }
    None
}

/// Removes a tagged HTML block from `content`, returning `None` if the tag is absent.
pub fn remove_tagged_block(content: &str, tag: &str) -> Option<String> {
    let (start, end, _) = find_tagged_block(content, tag)?;
    let before = content[..start].trim_end_matches(['\r', '\n']);
    let after = content[end..].trim_start_matches(['\r', '\n']);
    let out = match (before.is_empty(), after.is_empty()) {
        (true, true) => String::new(),
        (true, false) => after.to_string(),
        (false, true) => format!("{before}\n"),
        (false, false) => format!("{before}\n\n{after}"),
    };
    Some(out)
}

pub(super) fn remove_tagged_rules_from_file(path: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    if !path.exists() {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    let content = fs::read_to_string(path)?;
    let mut updated = content.clone();
    let mut changed = false;
    for tag in [TOKRIM_TAG, CODEMODE_TAG] {
        if let Some(next) = remove_tagged_block(&updated, tag) {
            updated = next;
            changed = true;
        }
    }
    if !changed {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(path.to_path_buf()));
    }
    fs::write(path, updated)?;
    Ok(InitOutcome::Removed(path.to_path_buf()))
}

/// Applies a version-tagged Markdown section to `path`, updating in place if the tag exists
/// with outdated content/version and leaving legacy untagged sections untouched.
pub fn apply_tagged_section_to_file(
    path: &Path,
    tag: &str,
    header: &str,
    block: &str,
    legacy_marker: &str,
    is_cursor_mdc: bool,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    let wrapped = wrap_tagged_block(tag, header, block);

    if path.exists() {
        let content = fs::read_to_string(path)?;
        if let Some((start, end, _)) = find_tagged_block(&content, tag) {
            if &content[start..end] == wrapped.as_str() {
                return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
            }
            if dry_run {
                return Ok(InitOutcome::WouldModify(path.to_path_buf()));
            }
            let mut next = String::with_capacity(content.len() + wrapped.len());
            next.push_str(&content[..start]);
            next.push_str(&wrapped);
            next.push_str(&content[end..]);
            fs::write(path, next)?;
            return Ok(InitOutcome::Updated(path.to_path_buf()));
        }
        if content.contains(legacy_marker) {
            return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
        }
        if dry_run {
            return Ok(InitOutcome::WouldModify(path.to_path_buf()));
        }
        let mut file = OpenOptions::new().append(true).open(path)?;
        if !content.is_empty() && !content.ends_with('\n') {
            file.write_all(b"\n")?;
        }
        if !content.is_empty() && !content.ends_with("\n\n") {
            file.write_all(b"\n")?;
        }
        file.write_all(wrapped.as_bytes())?;
        return Ok(InitOutcome::Appended(path.to_path_buf()));
    }

    if dry_run {
        return Ok(InitOutcome::WouldModify(path.to_path_buf()));
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    if is_cursor_mdc {
        // Cursor `.mdc` rules use YAML frontmatter so they apply globally.
        let header = format!(
            "---\ndescription: Use tkr to compact CLI output ({} supported tools incl. gh, glab, kubectl, docker, git, pytest, cargo, go, curl, wget)\nalwaysApply: true\n---\n\n",
            crate::router::PRIMARY_BINARIES.len()
        );
        file.write_all(header.as_bytes())?;
    }
    file.write_all(wrapped.as_bytes())?;
    Ok(InitOutcome::Created(path.to_path_buf()))
}

/// Shared idempotent Markdown section appender used by both `tkr` rules and `--code-mode`.
pub fn apply_section_to_file(
    path: &Path,
    header: &str,
    block: &str,
    marker: &str,
    is_cursor_mdc: bool,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    let tag = if marker == "Code Mode" {
        CODEMODE_TAG
    } else {
        TOKRIM_TAG
    };
    apply_tagged_section_to_file(path, tag, header, block, marker, is_cursor_mdc, dry_run)
}
