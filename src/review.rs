//! Pre-commit diff reviewer (`tkr review`).
//!
//! Analyzes staged changes, working-tree diffs, git ranges, or piped unified diffs
//! locally in a few milliseconds. Reuses [`crate::transformer::diff`] noise classifiers,
//! [`crate::transformer::redact`] secret detection, and [`crate::outline`] symbol extraction.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::outline;
use crate::transformer::diff::{is_generated_noise_path, is_lockfile_path};
use crate::ui;

mod render;
mod rules;

use render::{render_json, render_text, render_text_with_palette};
use rules::*;

/// Formats a [`ReviewReport`] for terminal output with explicit color control.
pub fn format_review_text(report: &ReviewReport, max_findings: usize, use_color: bool) -> String {
    render_text_with_palette(report, max_findings, ui::Palette::new(use_color))
}

const DEFAULT_MAX_FINDINGS: usize = 20;
const LARGE_DIFF_LINES: usize = 500;
const LARGE_FILE_ADDED_LINES: usize = 300;
const MAX_STDIN_BYTES: u64 = 32 * 1024 * 1024;

/// Severity level for a [`ReviewFinding`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Warn = 1,
    High = 2,
    Critical = 3,
}

impl Severity {
    /// Lowercase wire/display name (`critical`, `high`, `warn`).
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Critical => "critical",
            Severity::High => "high",
            Severity::Warn => "warn",
        }
    }

    fn parse_threshold(raw: &str) -> Option<Option<Severity>> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" | "off" => Some(None),
            "warn" | "warning" | "low" => Some(Some(Severity::Warn)),
            "high" => Some(Some(Severity::High)),
            "critical" | "crit" => Some(Some(Severity::Critical)),
            _ => None,
        }
    }
}

/// One deterministic review finding anchored to a file and optional new-file line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewFinding {
    pub severity: Severity,
    pub category: &'static str,
    pub file: String,
    pub line: Option<usize>,
    pub message: String,
    pub snippet: Option<String>,
}

/// Aggregate blast-radius metrics computed from a unified diff.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BlastRadius {
    pub files_changed: usize,
    pub source_files_changed: usize,
    pub test_files_changed: usize,
    pub lockfiles_ignored: usize,
    pub generated_ignored: usize,
    pub binary_files: usize,
    pub lines_added: usize,
    pub lines_removed: usize,
    pub deps_added: Vec<(String, String)>,
    pub public_added: Vec<(String, String)>,
    pub public_removed: Vec<(String, String)>,
    pub tests_added: usize,
    pub tests_removed: usize,
    pub tests_skipped: usize,
}

/// Complete structured report produced by [`analyze_diff`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReviewReport {
    pub source: String,
    pub radius: BlastRadius,
    pub findings: Vec<ReviewFinding>,
}

impl ReviewReport {
    /// Highest finding severity present, or `None` when clean.
    pub fn max_severity(&self) -> Option<Severity> {
        self.findings.iter().map(|f| f.severity).max()
    }

    /// Crisp single-word verdict (`CLEAN`, `WARN`, `HIGH`, `CRITICAL`).
    pub fn verdict(&self) -> &'static str {
        match self.max_severity() {
            None => "CLEAN",
            Some(Severity::Warn) => "WARN",
            Some(Severity::High) => "HIGH",
            Some(Severity::Critical) => "CRITICAL",
        }
    }

    /// Returns `true` when any finding meets or exceeds `threshold`.
    pub fn fails_threshold(&self, threshold: Option<Severity>) -> bool {
        threshold.is_some_and(|t| self.max_severity().is_some_and(|m| m >= t))
    }
}

/// CLI entrypoint for `tkr review [options] [ref-or-range]`.
pub fn run_review(args: &[String]) -> i32 {
    let mut staged = false;
    let mut last_n: Option<usize> = None;
    let mut branch = false;
    let mut base: Option<String> = None;
    let mut git_ref: Option<String> = None;
    let mut fail_on: Option<Severity> = None;
    let mut max_findings = DEFAULT_MAX_FINDINGS;
    let mut as_json = false;
    let mut no_color = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print_help();
                return 0;
            }
            "--staged" | "--cached" => staged = true,
            "--branch" => branch = true,
            "--last" => {
                if let Some(next) = args.get(i + 1)
                    && !next.starts_with('-')
                    && next.bytes().all(|b| b.is_ascii_digit())
                {
                    match next.parse::<usize>() {
                        Ok(n) if n >= 1 => {
                            last_n = Some(n);
                            i += 1;
                        }
                        _ => {
                            eprintln!("tkr review: invalid --last count '{next}' (expected >= 1)");
                            return 2;
                        }
                    }
                } else {
                    last_n = Some(1);
                }
            }
            "--strict" => fail_on = Some(Severity::High),
            "--base" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr review: missing value for --base");
                    return 2;
                };
                if v.starts_with('-') {
                    eprintln!("tkr review: invalid --base ref '{v}'");
                    return 2;
                }
                base = Some(v.clone());
                i += 1;
            }
            "--fail-on" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr review: missing value for --fail-on");
                    return 2;
                };
                match Severity::parse_threshold(v) {
                    Some(t) => fail_on = t,
                    None => {
                        eprintln!(
                            "tkr review: invalid --fail-on '{v}' (expected critical, high, warn, or none)"
                        );
                        return 2;
                    }
                }
                i += 1;
            }
            "--max-findings" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr review: missing value for --max-findings");
                    return 2;
                };
                match v.parse::<usize>() {
                    Ok(n) => max_findings = n,
                    Err(_) => {
                        eprintln!("tkr review: invalid --max-findings '{v}'");
                        return 2;
                    }
                }
                i += 1;
            }
            "--json" => as_json = true,
            "--no-color" => no_color = true,
            other if other.starts_with('-') => {
                let flags = [
                    "--staged",
                    "--cached",
                    "--last",
                    "--branch",
                    "--base",
                    "--strict",
                    "--fail-on",
                    "--max-findings",
                    "--json",
                    "--no-color",
                    "--help",
                ];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr review: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr review: unknown option '{other}'");
                }
                return 2;
            }
            other => {
                if git_ref.is_some() {
                    eprintln!("tkr review: unexpected extra argument '{other}'");
                    return 2;
                }
                git_ref = Some(other.to_string());
            }
        }
        i += 1;
    }

    let mode_count = usize::from(staged)
        + usize::from(last_n.is_some())
        + usize::from(branch)
        + usize::from(base.is_some())
        + usize::from(git_ref.is_some());
    if mode_count > 1 {
        eprintln!(
            "tkr review: combine at most one of --staged, --last, --branch, --base, or <ref-range>"
        );
        return 2;
    }

    let (diff_text, source) = match load_diff(
        staged,
        last_n,
        branch,
        base.as_deref(),
        git_ref.as_deref(),
    ) {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            let untracked = count_untracked_files();
            if as_json {
                let empty = ReviewReport {
                    source: "clean".to_string(),
                    ..ReviewReport::default()
                };
                let _ = writeln!(io::stdout(), "{}", render_json(&empty));
            } else if untracked > 0 {
                println!(
                    "No staged or unstaged diff found ({untracked} untracked file(s) not yet staged).\n\
                     Tip: run `git add -N .` to preview untracked files, `tkr review --last` for HEAD, or `tkr review <ref>`."
                );
            } else if branch {
                println!(
                    "Nothing ahead of the default branch to review.\n\
                     Tip: run `tkr review --last` or `tkr review --last 3` to review recent commits."
                );
            } else {
                println!(
                    "Nothing to review: working tree and staging area are clean.\n\
                     Tip: run `tkr review --last`, `tkr review --last 3`, or `tkr review --branch`."
                );
            }
            return 0;
        }
        Err(msg) => {
            eprintln!("tkr review: {msg}");
            return 1;
        }
    };

    let report = analyze_diff(&diff_text, &source);
    let mut stdout = io::stdout().lock();
    if as_json {
        let _ = writeln!(stdout, "{}", render_json(&report));
    } else {
        let _ = write!(stdout, "{}", render_text(&report, max_findings, no_color));
        if source == "working-tree" {
            let untracked = count_untracked_files();
            if untracked > 0 {
                let _ = writeln!(
                    stdout,
                    "Note: {untracked} untracked file(s) are not included in `git diff` (stage with `git add -N .` to include)."
                );
            }
        }
    }
    if report.fails_threshold(fail_on) {
        1
    } else {
        0
    }
}

fn print_help() {
    println!(
        "Usage: tkr review [options] [ref-or-range]\n\n\
         Check diffs before committing: secrets, sensitive files, new dependencies,\n\
         weakened/skipped tests, unsafe patterns, public API changes, swallowed errors,\n\
         debug leftovers, and diff size.\n\n\
         Input modes (auto-selects stdin -> staged -> unstaged when omitted):\n  \
           --staged, --cached    Review staged index changes\n  \
           --last [N]            Review last N commit(s) combined (default: 1, i.e. HEAD)\n  \
           --branch              Review all commits ahead of default branch (origin/main, main, master)\n  \
           --base <ref>          Review `<ref>...HEAD` merge-base diff\n  \
           <ref-or-range>        Review explicit git diff target (e.g. `main...HEAD`)\n\n\
         Options:\n  \
           --strict              Exit 1 on high or critical findings (alias for --fail-on high)\n  \
           --fail-on <level>     Exit 1 threshold: critical | high | warn | none (default: none)\n  \
           --max-findings <N>    Max findings shown per severity group (default: 20, 0 = all)\n  \
           --json                Emit machine-readable JSON report\n  \
           --no-color            Disable ANSI colors\n  \
           -h, --help            Print help"
    );
}

fn load_diff(
    staged: bool,
    last_n: Option<usize>,
    branch: bool,
    base: Option<&str>,
    git_ref: Option<&str>,
) -> Result<Option<(String, String)>, String> {
    let explicit_git = staged || last_n.is_some() || branch || base.is_some() || git_ref.is_some();
    if !explicit_git && !io::stdin().is_terminal() {
        let mut buf = Vec::new();
        io::stdin()
            .take(MAX_STDIN_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|e| format!("failed to read stdin: {e}"))?;
        if buf.len() as u64 > MAX_STDIN_BYTES {
            return Err("stdin diff exceeds 32 MB limit".to_string());
        }
        let text = String::from_utf8_lossy(&buf).into_owned();
        if text.trim().is_empty() {
            return Ok(None);
        }
        return Ok(Some((text, "stdin".to_string())));
    }

    if staged {
        let out = run_git_diff(&["diff", "--staged", "--no-color", "--no-ext-diff"])?;
        return Ok((!out.trim().is_empty()).then_some((out, "staged".to_string())));
    }
    if let Some(n) = last_n {
        if n == 1 {
            // `-m --first-parent` guarantees standard unified diffs even on merge commits.
            let out = run_git_diff(&[
                "show",
                "-m",
                "--first-parent",
                "--no-color",
                "--no-ext-diff",
                "--format=",
                "HEAD",
            ])?;
            return Ok((!out.trim().is_empty()).then_some((out, "HEAD".to_string())));
        }
        let count_out = run_git_diff(&["rev-list", "--count", "HEAD"])?;
        let total: usize = count_out.trim().parse().unwrap_or(0);
        if total == 0 {
            return Ok(None);
        }
        let (range, label) = if total <= n {
            // Resolve the repo's empty tree hash dynamically (works on both SHA-1 and SHA-256 repos).
            let empty_tree = run_git_diff(&["hash-object", "-t", "tree", "/dev/null"])
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| s.len() >= 40)
                .unwrap_or_else(|| "4b825dc642cb6eb9a060e54bf8d69288fbee4904".to_string());
            (
                format!("{empty_tree}..HEAD"),
                format!("last {total} commit(s)"),
            )
        } else {
            (format!("HEAD~{n}..HEAD"), format!("last {n} commits"))
        };
        let out = run_git_diff(&["diff", "--no-color", "--no-ext-diff", &range])?;
        return Ok((!out.trim().is_empty()).then_some((out, label)));
    }
    if branch {
        let Some(base_ref) = detect_default_branch() else {
            return Err(
                "could not detect default branch (pass `--base <ref>`, e.g. `--base main`)"
                    .to_string(),
            );
        };
        let cur = run_git_diff(&["branch", "--show-current"])
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if cur == base_ref {
            return Ok(None);
        }
        let range = format!("{base_ref}...HEAD");
        let out = run_git_diff(&["diff", "--no-color", "--no-ext-diff", &range])?;
        return Ok((!out.trim().is_empty()).then_some((out, range)));
    }
    if let Some(b) = base {
        let range = format!("{b}...HEAD");
        let out = run_git_diff(&["diff", "--no-color", "--no-ext-diff", &range])?;
        return Ok((!out.trim().is_empty()).then_some((out, range)));
    }
    if let Some(r) = git_ref {
        let out = run_git_diff(&["diff", "--no-color", "--no-ext-diff", r])?;
        return Ok((!out.trim().is_empty()).then_some((out, r.to_string())));
    }

    // Auto mode: prefer staged changes when present, else working-tree changes.
    let staged_out = run_git_diff(&["diff", "--staged", "--no-color", "--no-ext-diff"])?;
    if !staged_out.trim().is_empty() {
        return Ok(Some((staged_out, "staged".to_string())));
    }
    let work_out = run_git_diff(&["diff", "--no-color", "--no-ext-diff"])?;
    if !work_out.trim().is_empty() {
        return Ok(Some((work_out, "working-tree".to_string())));
    }
    Ok(None)
}

fn detect_default_branch() -> Option<String> {
    if let Ok(sym) = run_git_diff(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]) {
        let name = sym.trim();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    for cand in ["origin/main", "main", "origin/master", "master"] {
        if Command::new("git")
            .arg("--no-optional-locks")
            .args(["rev-parse", "--verify", "--quiet", cand])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return Some(cand.to_string());
        }
    }
    None
}

fn count_untracked_files() -> usize {
    let Ok(out) = Command::new("git")
        .arg("--no-optional-locks")
        .args(["ls-files", "--others", "--exclude-standard"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count()
}

fn run_git_diff(args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("--no-optional-locks")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("failed to run git: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("git {} failed", args.join(" "))
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

// ============================================================================
// Diff Analyzer
// ============================================================================

#[derive(Default)]
pub(super) struct FileState {
    pub(super) path: String,
    is_deleted: bool,
    is_binary: bool,
    is_lockfile: bool,
    is_generated: bool,
    is_doc: bool,
    is_test: bool,
    is_source: bool,
    ext: String,
    lines_added: usize,
    lines_removed: usize,
    new_line: usize,
    in_hunk: bool,
    // Dependency manifest section tracking
    pub(super) cargo_dep_section: bool,
    pub(super) pkg_json_dep_depth: usize,
    pub(super) pkg_json_brace_depth: usize,
    pub(super) go_mod_in_require: bool,
    pub(super) py_in_deps: bool,
    deps_added: Vec<(usize, String, String)>,
    deps_removed: BTreeSet<String>,
    // Multi-line swallowed error tracking
    prev_added_except: Option<usize>,
    prev_added_empty_catch: Option<usize>,
    // Inline Rust `#[cfg(test)]` awareness
    in_rust_cfg_test: bool,
    // Per-file test delta tracking
    tests_added: usize,
    tests_removed: usize,
    asserts_added: usize,
    asserts_removed: usize,
    // Public API symbol tracking
    added_pub_syms: BTreeMap<String, usize>,
    removed_pub_syms: BTreeSet<String>,
    // Grouped hygiene noise counts (prevent flooding on big PRs)
    todo_hits: Vec<(usize, String)>,
    allow_hits: Vec<(usize, String)>,
}

fn parse_plus_plus_plus_path(line: &str) -> Option<String> {
    if let Some(p) = line.strip_prefix("+++ b/") {
        return Some(unquote_git_path(p));
    }
    if line.starts_with("+++ \"b/") {
        let decoded = unquote_git_path(&line[4..]);
        return Some(decoded.strip_prefix("b/").unwrap_or(&decoded).to_string());
    }
    None
}

/// Parses a unified diff and returns a deterministic [`ReviewReport`].
pub fn analyze_diff(diff_text: &str, source_label: &str) -> ReviewReport {
    let mut report = ReviewReport {
        source: source_label.to_string(),
        ..ReviewReport::default()
    };
    let mut cur: Option<FileState> = None;

    for raw_line in diff_text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("diff --git ") {
            if let Some(state) = cur.take() {
                finalize_file(state, &mut report);
            }
            let path = parse_diff_git_path(rest);
            cur = Some(new_file_state(path));
            continue;
        }
        let Some(ref mut st) = cur else {
            // Support headerless single-file unified diffs (`--- a/...` / `+++ b/...` or quoted `"b/..."`)
            if let Some(p) = parse_plus_plus_plus_path(line) {
                cur = Some(new_file_state(p));
            }
            continue;
        };

        if !st.in_hunk {
            if line == "+++ /dev/null" {
                st.is_deleted = true;
                continue;
            }
            if let Some(decoded) = parse_plus_plus_plus_path(line) {
                if decoded != st.path {
                    *st = new_file_state(decoded);
                }
                continue;
            }
            if line.starts_with("Binary files ") && line.ends_with(" differ") {
                st.is_binary = true;
                continue;
            }
        }

        if let Some((new_start, hunk_ctx)) = parse_hunk_new_start_and_context(line) {
            st.in_hunk = true;
            st.new_line = new_start;
            st.prev_added_except = None;
            st.prev_added_empty_catch = None;
            if let Some(ctx) = hunk_ctx {
                update_manifest_state(st, ctx);
                if st.ext == "rs" && ctx.contains("mod tests") {
                    st.in_rust_cfg_test = true;
                }
            }
            continue;
        }
        if !st.in_hunk {
            continue;
        }

        if line == "\\ No newline at end of file" {
            continue;
        }
        if let Some(content) = line.strip_prefix('+') {
            st.lines_added += 1;
            let ln = st.new_line;
            st.new_line += 1;
            inspect_added_line(st, ln, content, &mut report);
        } else if let Some(content) = line.strip_prefix('-') {
            st.lines_removed += 1;
            st.prev_added_except = None;
            st.prev_added_empty_catch = None;
            inspect_removed_line(st, content);
        } else if let Some(content) = line.strip_prefix(' ') {
            st.new_line += 1;
            st.prev_added_except = None;
            st.prev_added_empty_catch = None;
            update_manifest_state(st, content);
        }
    }

    if let Some(state) = cur.take() {
        finalize_file(state, &mut report);
    }

    // Cross-file aggregate checks
    if report.radius.source_files_changed >= 2 && report.radius.test_files_changed == 0 {
        report.findings.push(ReviewFinding {
            severity: Severity::Warn,
            category: "tests",
            file: "(diff)".to_string(),
            line: None,
            message: format!(
                "{} source file(s) changed, 0 test file(s) touched",
                report.radius.source_files_changed
            ),
            snippet: None,
        });
    }
    let total_delta = report.radius.lines_added + report.radius.lines_removed;
    if total_delta > LARGE_DIFF_LINES {
        report.findings.push(ReviewFinding {
            severity: Severity::Warn,
            category: "size",
            file: "(diff)".to_string(),
            line: None,
            message: format!(
                "large diff: +{}/-{} ({} non-lockfile lines) across {} file(s)",
                report.radius.lines_added,
                report.radius.lines_removed,
                total_delta,
                report.radius.files_changed
            ),
            snippet: None,
        });
    }

    // Sort deterministically: Critical -> High -> Warn, then file, then line.
    report.findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.category.cmp(b.category))
    });
    report
}

fn new_file_state(path: String) -> FileState {
    let ext = Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let is_lockfile = is_lockfile_path(&path);
    let is_generated = is_generated_noise_path(&path);
    let is_doc = is_doc_path(&path, &ext);
    let is_test = is_test_path(&path);
    let is_source = !is_lockfile && !is_generated && !is_doc && !is_test && is_code_ext(&ext);
    FileState {
        path,
        is_lockfile,
        is_generated,
        is_doc,
        is_test,
        is_source,
        ext,
        ..FileState::default()
    }
}

fn finalize_file(st: FileState, report: &mut ReviewReport) {
    report.radius.files_changed += 1;
    if st.is_binary {
        report.radius.binary_files += 1;
        return;
    }
    if st.is_lockfile {
        report.radius.lockfiles_ignored += 1;
        return;
    }
    if st.is_generated {
        report.radius.generated_ignored += 1;
        return;
    }

    report.radius.lines_added += st.lines_added;
    report.radius.lines_removed += st.lines_removed;
    report.radius.tests_added += st.tests_added;
    report.radius.tests_removed += st.tests_removed;

    if st.is_test {
        report.radius.test_files_changed += 1;
    } else if st.is_source && !st.is_deleted {
        report.radius.source_files_changed += 1;
    }

    // Sensitive file warning (added or modified, not deleted)
    if !st.is_deleted && is_sensitive_filename(&st.path) {
        report.findings.push(ReviewFinding {
            severity: Severity::Critical,
            category: "secret-file",
            file: st.path.clone(),
            line: None,
            message: "sensitive credential/key file modified or added".to_string(),
            snippet: None,
        });
    }

    // New dependencies (excluding version bumps where the same package was removed in this file)
    let mut seen_deps = BTreeSet::new();
    for (line_no, dep, snip) in st.deps_added {
        if st.deps_removed.contains(&dep) || !seen_deps.insert(dep.clone()) {
            continue;
        }
        report
            .radius
            .deps_added
            .push((st.path.clone(), dep.clone()));
        report.findings.push(ReviewFinding {
            severity: Severity::High,
            category: "dep",
            file: st.path.clone(),
            line: Some(line_no),
            message: format!("new dependency added: `{dep}`"),
            snippet: Some(snip),
        });
    }

    // Net deleted tests or assertions in a single file
    if st.tests_removed > st.tests_added {
        let net = st.tests_removed - st.tests_added;
        report.findings.push(ReviewFinding {
            severity: Severity::High,
            category: "test",
            file: st.path.clone(),
            line: None,
            message: format!(
                "{net} test(s) removed without replacement (-{}/+{})",
                st.tests_removed, st.tests_added
            ),
            snippet: None,
        });
    } else if st.is_test && st.asserts_removed > st.asserts_added && st.asserts_removed >= 2 {
        report.findings.push(ReviewFinding {
            severity: Severity::Warn,
            category: "test",
            file: st.path.clone(),
            line: None,
            message: format!(
                "test assertions decreased (-{}/+{})",
                st.asserts_removed, st.asserts_added
            ),
            snippet: None,
        });
    }

    // Public API delta (exclude modified-in-place same symbol name)
    for (name, line) in &st.added_pub_syms {
        if !st.removed_pub_syms.contains(name) {
            report
                .radius
                .public_added
                .push((st.path.clone(), name.clone()));
        } else {
            let _ = line;
        }
    }
    for name in &st.removed_pub_syms {
        if !st.added_pub_syms.contains_key(name) {
            report
                .radius
                .public_removed
                .push((st.path.clone(), name.clone()));
            report.findings.push(ReviewFinding {
                severity: Severity::Warn,
                category: "api",
                file: st.path.clone(),
                line: None,
                message: format!("public symbol removed: `{name}`"),
                snippet: None,
            });
        }
    }

    // Single-file bloat check
    if !st.is_doc && !st.is_test && st.lines_added > LARGE_FILE_ADDED_LINES {
        report.findings.push(ReviewFinding {
            severity: Severity::Warn,
            category: "size",
            file: st.path.clone(),
            line: None,
            message: format!(
                "large single-file addition: +{} lines (consider splitting)",
                st.lines_added
            ),
            snippet: None,
        });
    }

    // Grouped lint-bypass directives
    if st.allow_hits.len() == 1 {
        let (ln, snip) = &st.allow_hits[0];
        report.findings.push(ReviewFinding {
            severity: Severity::Warn,
            category: "suppress",
            file: st.path.clone(),
            line: Some(*ln),
            message: "lint/type check suppression added".to_string(),
            snippet: Some(snip.clone()),
        });
    } else if st.allow_hits.len() > 1 {
        let (ln, snip) = &st.allow_hits[0];
        report.findings.push(ReviewFinding {
            severity: Severity::Warn,
            category: "suppress",
            file: st.path.clone(),
            line: Some(*ln),
            message: format!(
                "{} lint/type check suppressions added in this file",
                st.allow_hits.len()
            ),
            snippet: Some(snip.clone()),
        });
    }

    // Grouped TODO/FIXME/HACK comments
    if st.todo_hits.len() == 1 {
        let (ln, snip) = &st.todo_hits[0];
        report.findings.push(ReviewFinding {
            severity: Severity::Warn,
            category: "hygiene",
            file: st.path.clone(),
            line: Some(*ln),
            message: "TODO/FIXME/HACK placeholder added".to_string(),
            snippet: Some(snip.clone()),
        });
    } else if st.todo_hits.len() > 1 {
        let (ln, snip) = &st.todo_hits[0];
        report.findings.push(ReviewFinding {
            severity: Severity::Warn,
            category: "hygiene",
            file: st.path.clone(),
            line: Some(*ln),
            message: format!("{} TODO/FIXME/HACK placeholders added", st.todo_hits.len()),
            snippet: Some(snip.clone()),
        });
    }
}

fn inspect_added_line(
    st: &mut FileState,
    line_no: usize,
    content: &str,
    report: &mut ReviewReport,
) {
    // 1. Scan EVERY non-lockfile/non-generated added line (including docs & tests!) for secrets.
    if !st.is_lockfile
        && !st.is_generated
        && let Some((tag, safe_snip)) = detect_secret(content)
    {
        let is_priv_key = tag == "PRIVATE_KEY";
        let test_ctx = st.is_test || st.in_rust_cfg_test;
        let is_placeholder = test_ctx && !is_priv_key && looks_like_placeholder_secret(content);
        let sev = if is_priv_key || !test_ctx {
            Severity::Critical
        } else if is_placeholder {
            Severity::Warn
        } else {
            Severity::High
        };
        let suffix = if is_placeholder {
            " (placeholder in test file)"
        } else if test_ctx && !is_priv_key {
            " (in test file)"
        } else {
            ""
        };
        report.findings.push(ReviewFinding {
            severity: sev,
            category: "secret",
            file: st.path.clone(),
            line: Some(line_no),
            message: format!("{tag} detected on added line{suffix}"),
            snippet: Some(safe_snip),
        });
    }

    if st.is_lockfile || st.is_generated {
        return;
    }

    // 2. Supply-chain / dependency additions across common manifests (version bumps filtered in finalize).
    if let Some(dep) = detect_added_dependency(st, content) {
        st.deps_added
            .push((line_no, dep, safe_snippet(content, 100)));
    }
    update_manifest_state(st, content);

    if st.is_doc {
        return;
    }

    let trimmed = content.trim();
    if trimmed.is_empty() {
        return;
    }
    if st.ext == "rs" && trimmed.starts_with("#[cfg(test)]") {
        st.in_rust_cfg_test = true;
    }

    // 3. Test counters & skipped/ignored tests.
    if is_test_decl(&st.ext, trimmed) {
        st.tests_added += 1;
    }
    if is_assertion_line(trimmed) {
        st.asserts_added += 1;
    }
    if is_test_skip_marker(trimmed) && !is_comment_line(trimmed) {
        report.radius.tests_skipped += 1;
        report.findings.push(ReviewFinding {
            severity: Severity::High,
            category: "test",
            file: st.path.clone(),
            line: Some(line_no),
            message: "test marked skipped/ignored".to_string(),
            snippet: Some(safe_snippet(trimmed, 100)),
        });
    }

    // 4. Placeholder / TODO comments & lint suppressions (skip TODO inside test assertions).
    if is_comment_line(trimmed) {
        if has_todo_marker(trimmed) {
            st.todo_hits.push((line_no, safe_snippet(trimmed, 100)));
        }
        if is_comment_suppression(trimmed) {
            st.allow_hits.push((line_no, safe_snippet(trimmed, 100)));
        }
        return;
    }
    if is_attr_suppression(trimmed) {
        st.allow_hits.push((line_no, safe_snippet(trimmed, 100)));
    }

    // 5. Public API / exported symbol extraction (reuses `src/outline.rs`).
    // Pass raw `content` (preserving leading indentation) so Python class methods aren't misclassified as module exports.
    if !st.is_test && !st.in_rust_cfg_test && is_code_ext(&st.ext) {
        for sym in outline::extract_symbols(&st.ext, content) {
            if sym.exported && !sym.name.is_empty() {
                st.added_pub_syms.entry(sym.name).or_insert(line_no);
            }
        }
    }

    // 6. Multi-line swallowed errors (Python `except:` -> `pass`, JS/Go `catch {` -> `}`).
    if let Some(prev_ln) = st.prev_added_except.take()
        && (trimmed == "pass" || trimmed == "...")
    {
        report.findings.push(ReviewFinding {
            severity: Severity::High,
            category: "error",
            file: st.path.clone(),
            line: Some(prev_ln),
            message: "swallowed exception (`except` followed by `pass`/`...`)".to_string(),
            snippet: Some(safe_snippet(trimmed, 100)),
        });
    }
    if let Some(prev_ln) = st.prev_added_empty_catch.take()
        && trimmed == "}"
    {
        report.findings.push(ReviewFinding {
            severity: Severity::High,
            category: "error",
            file: st.path.clone(),
            line: Some(prev_ln),
            message: "empty `catch` block swallows errors".to_string(),
            snippet: Some("catch { }".to_string()),
        });
    }
    if is_python_except_header(trimmed) {
        if trimmed.ends_with(": pass") || trimmed.ends_with(":pass") || trimmed.ends_with(": ...") {
            report.findings.push(ReviewFinding {
                severity: Severity::High,
                category: "error",
                file: st.path.clone(),
                line: Some(line_no),
                message: "swallowed exception (`except: pass`)".to_string(),
                snippet: Some(safe_snippet(trimmed, 100)),
            });
        } else {
            st.prev_added_except = Some(line_no);
        }
    }
    if is_empty_catch_single_line(trimmed) {
        report.findings.push(ReviewFinding {
            severity: Severity::High,
            category: "error",
            file: st.path.clone(),
            line: Some(line_no),
            message: "empty `catch` block swallows errors".to_string(),
            snippet: Some(safe_snippet(trimmed, 100)),
        });
    } else if is_catch_open_line(trimmed) {
        st.prev_added_empty_catch = Some(line_no);
    }

    // 7. High-risk execution, TLS bypass, SQL string-building, and Rust `unsafe`.
    if !st.is_test && !st.in_rust_cfg_test {
        if let Some((sev, cat, msg)) = detect_risky_pattern(&st.ext, trimmed) {
            report.findings.push(ReviewFinding {
                severity: sev,
                category: cat,
                file: st.path.clone(),
                line: Some(line_no),
                message: msg.to_string(),
                snippet: Some(safe_snippet(trimmed, 100)),
            });
        }
        if let Some(msg) = detect_debug_leftover(&st.ext, trimmed) {
            report.findings.push(ReviewFinding {
                severity: Severity::Warn,
                category: "debug",
                file: st.path.clone(),
                line: Some(line_no),
                message: msg.to_string(),
                snippet: Some(safe_snippet(trimmed, 100)),
            });
        }
    }
}

fn inspect_removed_line(st: &mut FileState, content: &str) {
    if st.is_lockfile || st.is_generated || st.is_doc {
        return;
    }
    if let Some(dep) = detect_added_dependency(st, content) {
        st.deps_removed.insert(dep);
    }
    update_manifest_state(st, content);
    let trimmed = content.trim();
    if trimmed.is_empty() || is_comment_line(trimmed) {
        return;
    }
    if is_test_decl(&st.ext, trimmed) {
        st.tests_removed += 1;
    }
    if is_assertion_line(trimmed) {
        st.asserts_removed += 1;
    }
    if !st.is_test && !st.in_rust_cfg_test && is_code_ext(&st.ext) {
        for sym in outline::extract_symbols(&st.ext, content) {
            if sym.exported && !sym.name.is_empty() {
                st.removed_pub_syms.insert(sym.name);
            }
        }
    }
}
