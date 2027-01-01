//! Zero-LLM, deterministic pre-commit diff reviewer (`tkr review`).
//!
//! Analyzes staged changes, working-tree diffs, git ranges, or piped unified diffs
//! in a few milliseconds with zero network calls and zero extra AI cost.
//! Reuses [`crate::transformer::diff`] noise classifiers, [`crate::transformer::redact`]
//! secret detection, and [`crate::outline`] symbol extraction.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::json;

use crate::outline;
use crate::transformer::diff::{is_generated_noise_path, is_lockfile_path};
use crate::transformer::redact;
use crate::ui;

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
    let mut last = false;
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
            "--last" => last = true,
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
        + usize::from(last)
        + usize::from(base.is_some())
        + usize::from(git_ref.is_some());
    if mode_count > 1 {
        eprintln!("tkr review: combine at most one of --staged, --last, --base, or <ref-range>");
        return 2;
    }

    let (diff_text, source) = match load_diff(staged, last, base.as_deref(), git_ref.as_deref()) {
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
            } else {
                println!(
                    "Nothing to review — working tree and staging area are clean.\n\
                     Tip: run `tkr review --last` for HEAD or `tkr review <ref>` (e.g. `main...HEAD`)."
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
         Fast, zero-LLM pre-commit diff reviewer. Checks secrets, sensitive files,\n\
         new dependencies, weakened/skipped tests, unsafe patterns, public API changes,\n\
         swallowed errors, debug leftovers, and diff size.\n\n\
         Input modes (auto-selects stdin -> staged -> unstaged when omitted):\n  \
           --staged, --cached    Review staged index changes\n  \
           --last                Review HEAD commit (`git show HEAD`)\n  \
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
    last: bool,
    base: Option<&str>,
    git_ref: Option<&str>,
) -> Result<Option<(String, String)>, String> {
    let explicit_git = staged || last || base.is_some() || git_ref.is_some();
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
    if last {
        let out = run_git_diff(&["show", "--no-color", "--no-ext-diff", "--format=", "HEAD"])?;
        return Ok((!out.trim().is_empty()).then_some((out, "HEAD".to_string())));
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
struct FileState {
    path: String,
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
    cargo_dep_section: bool,
    pkg_json_dep_depth: usize,
    pkg_json_brace_depth: usize,
    go_mod_in_require: bool,
    py_in_deps: bool,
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
            // Support headerless single-file unified diffs (`--- a/...` / `+++ b/...`)
            if let Some(p) = line.strip_prefix("+++ b/") {
                cur = Some(new_file_state(p.to_string()));
            }
            continue;
        };

        if !st.in_hunk {
            if line == "+++ /dev/null" {
                st.is_deleted = true;
                continue;
            }
            if let Some(p) = line.strip_prefix("+++ b/") {
                let decoded = unquote_git_path(p);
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

        if let Some(new_start) = parse_hunk_new_start(line) {
            st.in_hunk = true;
            st.new_line = new_start;
            st.prev_added_except = None;
            st.prev_added_empty_catch = None;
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
    if !st.is_test && !st.in_rust_cfg_test && is_code_ext(&st.ext) {
        for sym in outline::extract_symbols(&st.ext, trimmed) {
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
        for sym in outline::extract_symbols(&st.ext, trimmed) {
            if sym.exported && !sym.name.is_empty() {
                st.removed_pub_syms.insert(sym.name);
            }
        }
    }
}

// ============================================================================
// Rule Helpers
// ============================================================================

fn detect_secret(line: &str) -> Option<(String, String)> {
    let redacted = redact::redact_secrets_always(line);
    if redacted == line {
        return None;
    }
    let tag = if let Some(pos) = redacted.find("[REDACTED:")
        && let Some(end_rel) = redacted[pos + 10..].find(']')
    {
        redacted[pos + 10..pos + 10 + end_rel].to_string()
    } else {
        "SECRET".to_string()
    };
    Some((tag, truncate_bytes(redacted.trim(), 100)))
}

fn looks_like_placeholder_secret(line: &str) -> bool {
    let low = line.to_ascii_lowercase();
    low.contains("abcdefgh")
        || low.contains("12345678")
        || low.contains("00000000")
        || low.contains("xxxxxxxx")
        || low.contains("example")
        || low.contains("placeholder")
        || low.contains("dummy")
        || low.contains("fake")
}

fn safe_snippet(s: &str, max_bytes: usize) -> String {
    let cleaned = redact::redact_secrets_always(s.trim());
    truncate_bytes(&cleaned, max_bytes)
}

fn update_manifest_state(st: &mut FileState, content: &str) {
    let fname = file_basename(&st.path);
    let trimmed = content.trim();
    if fname == "Cargo.toml" {
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let hdr = trimmed.trim_matches(['[', ']']).trim();
            st.cargo_dep_section = matches!(
                hdr,
                "dependencies" | "dev-dependencies" | "build-dependencies"
            ) || (hdr.starts_with("target.")
                && (hdr.ends_with(".dependencies")
                    || hdr.ends_with(".dev-dependencies")
                    || hdr.ends_with(".build-dependencies")));
        }
    } else if fname == "package.json" {
        let opens = trimmed.bytes().filter(|&b| b == b'{').count();
        let closes = trimmed.bytes().filter(|&b| b == b'}').count();
        let is_dep_key = [
            "\"dependencies\"",
            "\"devDependencies\"",
            "\"peerDependencies\"",
            "\"optionalDependencies\"",
        ]
        .iter()
        .any(|k| trimmed.starts_with(k) && trimmed.contains('{'));
        st.pkg_json_brace_depth = st.pkg_json_brace_depth.saturating_add(opens);
        if is_dep_key && st.pkg_json_dep_depth == 0 {
            st.pkg_json_dep_depth = st.pkg_json_brace_depth;
        }
        st.pkg_json_brace_depth = st.pkg_json_brace_depth.saturating_sub(closes);
        if st.pkg_json_dep_depth > 0 && st.pkg_json_brace_depth < st.pkg_json_dep_depth {
            st.pkg_json_dep_depth = 0;
        }
    } else if fname == "go.mod" {
        if trimmed.starts_with("require (") || trimmed == "require(" {
            st.go_mod_in_require = true;
        } else if trimmed == ")" {
            st.go_mod_in_require = false;
        }
    } else if fname == "pyproject.toml" {
        if trimmed.starts_with("dependencies = [") || trimmed.starts_with("dependencies=[") {
            st.py_in_deps = !trimmed.contains(']');
        } else if st.py_in_deps && trimmed.contains(']') {
            st.py_in_deps = false;
        }
    }
}

fn detect_added_dependency(st: &FileState, content: &str) -> Option<String> {
    let fname = file_basename(&st.path);
    let trimmed = content.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
        return None;
    }
    if fname == "Cargo.toml" && st.cargo_dep_section && !trimmed.starts_with('[') {
        let (name, _) = trimmed.split_once('=')?;
        let pkg = name.trim().trim_matches('"');
        if !pkg.is_empty()
            && pkg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Some(pkg.to_string());
        }
    } else if fname == "package.json"
        && st.pkg_json_dep_depth > 0
        && st.pkg_json_brace_depth == st.pkg_json_dep_depth
    {
        if let Some(rest) = trimmed.strip_prefix('"')
            && let Some((pkg, after)) = rest.split_once('"')
            && after.trim_start().starts_with(':')
            && !pkg.is_empty()
        {
            return Some(pkg.to_string());
        }
    } else if fname == "go.mod" {
        let line = trimmed.strip_prefix("require ").unwrap_or(trimmed);
        if (st.go_mod_in_require || trimmed.starts_with("require "))
            && !line.starts_with('(')
            && !line.starts_with(')')
            && let Some(mod_name) = line.split_whitespace().next()
            && mod_name.contains('.')
        {
            return Some(mod_name.to_string());
        }
    } else if fname.starts_with("requirements") && fname.ends_with(".txt") {
        if !trimmed.starts_with('-') {
            let pkg: String = trimmed
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect();
            if !pkg.is_empty() {
                return Some(pkg);
            }
        }
    } else if fname == "pyproject.toml"
        && st.py_in_deps
        && let Some(rest) = trimmed
            .strip_prefix('"')
            .or_else(|| trimmed.strip_prefix('\''))
    {
        let pkg: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            .collect();
        if !pkg.is_empty() {
            return Some(pkg);
        }
    }
    None
}

fn detect_risky_pattern(
    ext: &str,
    trimmed: &str,
) -> Option<(Severity, &'static str, &'static str)> {
    let low = trimmed.to_ascii_lowercase();
    if (low.contains("curl ") || low.contains("wget "))
        && (low.contains("| sh") || low.contains("| bash"))
    {
        return Some((
            Severity::Critical,
            "exec",
            "piping downloaded script directly to shell",
        ));
    }
    if trimmed.contains("dangerouslySetInnerHTML")
        || low.contains(".innerhtml =")
        || low.contains(".innerhtml=")
    {
        return Some((Severity::High, "sec", "raw HTML injection sink added"));
    }
    if trimmed.contains("shell=True") || trimmed.contains("os.system(") {
        return Some((
            Severity::High,
            "exec",
            "shell execution sink added (`shell=True` / `os.system`)",
        ));
    }
    if trimmed.contains("verify=False")
        || trimmed.contains("rejectUnauthorized: false")
        || trimmed.contains("InsecureSkipVerify: true")
    {
        return Some((
            Severity::High,
            "sec",
            "TLS certificate verification disabled",
        ));
    }
    if has_call_token(trimmed, "eval(")
        || trimmed.contains("child_process.exec(")
        || trimmed.contains("execSync(")
    {
        return Some((
            Severity::High,
            "exec",
            "dynamic code/command execution sink added",
        ));
    }
    if is_raw_sql_interp(trimmed) {
        return Some((
            Severity::High,
            "sec",
            "possible string-interpolated SQL query",
        ));
    }
    if ext == "rs"
        && (trimmed.contains("unsafe {")
            || trimmed.starts_with("unsafe fn ")
            || trimmed.contains(" unsafe fn "))
    {
        return Some((Severity::Warn, "unsafe", "Rust `unsafe` block/fn added"));
    }
    None
}

fn has_call_token(line: &str, token: &str) -> bool {
    let mut start = 0;
    while let Some(rel) = line[start..].find(token) {
        let abs = start + rel;
        let ok_before = abs == 0
            || !line.as_bytes()[abs - 1].is_ascii_alphanumeric()
                && line.as_bytes()[abs - 1] != b'_'
                && line.as_bytes()[abs - 1] != b'.';
        if ok_before {
            return true;
        }
        start = abs + token.len();
    }
    false
}

fn is_raw_sql_interp(trimmed: &str) -> bool {
    let upper = trimmed.to_ascii_uppercase();
    let has_sql = upper.contains("SELECT ") && upper.contains(" FROM ")
        || upper.contains("DELETE FROM ")
        || upper.contains("INSERT INTO ")
        || upper.contains("UPDATE ") && upper.contains(" SET ");
    if !has_sql {
        return false;
    }
    trimmed.contains("format!(")
        || trimmed.contains("f\"")
        || trimmed.contains("f'")
        || trimmed.contains("${")
        || trimmed.contains("\" +")
}

fn detect_debug_leftover(ext: &str, trimmed: &str) -> Option<&'static str> {
    if matches!(ext, "js" | "ts" | "jsx" | "tsx" | "mjs" | "cjs") {
        if trimmed.contains("console.log(") {
            return Some("leftover `console.log(...)`");
        }
        if trimmed == "debugger;" || trimmed == "debugger" {
            return Some("leftover `debugger` statement");
        }
    }
    if ext == "rs" {
        if trimmed.contains("dbg!(") {
            return Some("leftover `dbg!(...)` macro");
        }
        if trimmed.contains("todo!(") || trimmed.contains("unimplemented!(") {
            return Some("placeholder `todo!()` / `unimplemented!()`");
        }
    }
    if ext == "py" && (trimmed.contains("breakpoint()") || trimmed.contains("pdb.set_trace()")) {
        return Some("leftover Python debugger breakpoint");
    }
    None
}

fn is_test_decl(ext: &str, trimmed: &str) -> bool {
    match ext {
        "rs" => {
            trimmed == "#[test]" || trimmed == "#[tokio::test]" || trimmed.starts_with("fn test_")
        }
        "py" => trimmed.starts_with("def test_") || trimmed.starts_with("async def test_"),
        "go" => trimmed.starts_with("func Test"),
        "js" | "ts" | "jsx" | "tsx" | "mjs" | "cjs" => {
            trimmed.starts_with("it(")
                || trimmed.starts_with("test(")
                || trimmed.starts_with("it.only(")
        }
        _ => false,
    }
}

fn is_assertion_line(trimmed: &str) -> bool {
    trimmed.contains("assert!(")
        || trimmed.contains("assert_eq!(")
        || trimmed.contains("assert_ne!(")
        || trimmed.contains("expect(")
        || trimmed.contains("assert ")
        || trimmed.contains("pytest.raises(")
        || trimmed.contains("t.Fatal")
        || trimmed.contains("t.Error")
}

fn is_test_skip_marker(trimmed: &str) -> bool {
    trimmed.starts_with("#[ignore")
        || [
            "it.skip(",
            "test.skip(",
            "describe.skip(",
            "context.skip(",
            "suite.skip(",
            "pytest.skip(",
        ]
        .iter()
        .any(|p| trimmed.contains(p))
        || trimmed.starts_with("xit(")
        || trimmed.starts_with("xtest(")
        || trimmed.contains("@pytest.mark.skip")
        || trimmed.contains("@unittest.skip")
        || trimmed.contains("t.Skip(")
        || trimmed.contains("t.SkipNow(")
}

fn is_comment_line(trimmed: &str) -> bool {
    trimmed.starts_with("//")
        || trimmed.starts_with('#') && !trimmed.starts_with("#[")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
        || trimmed.starts_with("<!--")
}

fn has_todo_marker(trimmed: &str) -> bool {
    ["TODO", "FIXME", "HACK", "XXX"].iter().any(|m| {
        let Some(pos) = trimmed.find(m) else {
            return false;
        };
        let after = trimmed.as_bytes().get(pos + m.len()).copied();
        let before = pos
            .checked_sub(1)
            .and_then(|i| trimmed.as_bytes().get(i).copied());
        let ok_before = before.is_none_or(|b| !b.is_ascii_alphanumeric() && b != b'_');
        let ok_after = after.is_none_or(|b| matches!(b, b':' | b'(' | b' ' | b'-' | b'!'));
        ok_before && ok_after
    })
}

fn is_comment_suppression(trimmed: &str) -> bool {
    trimmed.contains("eslint-disable")
        || trimmed.contains("@ts-ignore")
        || trimmed.contains("@ts-expect-error")
        || trimmed.contains("@ts-nocheck")
        || trimmed.contains("noqa")
        || trimmed.contains("type: ignore")
        || trimmed.contains("nolint")
        || trimmed.contains("biome-ignore")
}

fn is_attr_suppression(trimmed: &str) -> bool {
    trimmed.starts_with("#[allow(")
        || trimmed.starts_with("#![allow(")
        || trimmed.starts_with("#[expect(")
}

fn is_python_except_header(trimmed: &str) -> bool {
    (trimmed == "except:" || trimmed.starts_with("except ")) && trimmed.contains(':')
}

fn is_empty_catch_single_line(trimmed: &str) -> bool {
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("catch{}") || (compact.contains("catch(") && compact.contains("){}"))
}

fn is_catch_open_line(trimmed: &str) -> bool {
    (trimmed.contains("catch ") || trimmed.contains("catch(")) && trimmed.ends_with('{')
}

fn is_sensitive_filename(path: &str) -> bool {
    let name = file_basename(path).to_ascii_lowercase();
    if matches!(
        name.as_str(),
        ".env.example" | ".env.sample" | ".env.template" | ".env.dist"
    ) {
        return false;
    }
    name == ".env"
        || name.starts_with(".env.")
        || matches!(
            name.as_str(),
            "id_rsa" | "id_ed25519" | "id_ecdsa" | "credentials.json" | ".npmrc" | ".pypirc"
        )
        || name.ends_with(".pem")
        || name.ends_with(".key")
        || name.ends_with(".p12")
        || name.ends_with(".pfx")
        || name.ends_with(".jks")
}

fn is_test_path(path: &str) -> bool {
    let low = path.replace('\\', "/").to_ascii_lowercase();
    let fname = file_basename(&low);
    low.starts_with("tests/")
        || low.contains("/tests/")
        || low.starts_with("test/")
        || low.contains("/test/")
        || low.contains("/__tests__/")
        || low.contains("/fixtures/")
        || fname.contains(".test.")
        || fname.contains(".spec.")
        || fname.ends_with("_test.rs")
        || fname.ends_with("_test.go")
        || fname.ends_with("_test.py")
        || fname.starts_with("test_")
}

fn is_doc_path(path: &str, ext: &str) -> bool {
    let low = path.replace('\\', "/").to_ascii_lowercase();
    matches!(
        ext,
        "md" | "txt" | "rst" | "adoc" | "svg" | "png" | "jpg" | "jpeg" | "gif"
    ) || low.starts_with("docs/")
        || low.contains("/docs/")
}

fn is_code_ext(ext: &str) -> bool {
    matches!(
        ext,
        "rs" | "py"
            | "js"
            | "ts"
            | "jsx"
            | "tsx"
            | "mjs"
            | "cjs"
            | "go"
            | "java"
            | "kt"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cc"
            | "cs"
            | "rb"
            | "php"
            | "swift"
            | "sh"
    )
}

fn file_basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn parse_diff_git_path(rest: &str) -> String {
    // Handle `a/foo b/bar` including quoted paths containing spaces.
    if let Some(idx) = rest.rfind(" \"b/") {
        let unq = unquote_git_path(&rest[idx + 1..]);
        return unq.strip_prefix("b/").unwrap_or(&unq).to_string();
    }
    if let Some(idx) = rest.rfind(" b/") {
        return rest[idx + 3..].trim().to_string();
    }
    rest.split_whitespace()
        .last()
        .unwrap_or("unknown")
        .trim_start_matches("b/")
        .to_string()
}

fn unquote_git_path(raw: &str) -> String {
    let s = raw.trim();
    if let Some(inner) = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        return inner
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
            .replace("\\t", "\t");
    }
    s.to_string()
}

fn parse_hunk_new_start(line: &str) -> Option<usize> {
    let rest = line.strip_prefix("@@ ")?;
    let (_, after_old) = rest.split_once(" +")?;
    let (new_part, _) = after_old.split_once(" @@")?;
    let start_str = new_part.split(',').next()?;
    start_str.trim().parse().ok()
}

fn truncate_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &s[..end])
}

// ============================================================================
// Rendering
// ============================================================================

fn render_text(report: &ReviewReport, max_findings: usize, no_color: bool) -> String {
    let p = ui::Palette::for_stdout(no_color);
    let r = &report.radius;
    let verdict = report.verdict();
    let v_color = match report.max_severity() {
        None => p.green,
        Some(Severity::Warn) => p.yellow,
        Some(Severity::High) | Some(Severity::Critical) => p.red,
    };

    let mut extras = Vec::new();
    if r.lockfiles_ignored > 0 {
        extras.push(format!("{} lockfile(s) ignored", r.lockfiles_ignored));
    }
    if r.generated_ignored > 0 {
        extras.push(format!("{} generated ignored", r.generated_ignored));
    }
    if r.binary_files > 0 {
        extras.push(format!("{} binary", r.binary_files));
    }
    let extra_str = if extras.is_empty() {
        String::new()
    } else {
        format!(", {}", extras.join(", "))
    };

    let mut out = format!(
        "{}tkr review{} ({} · {} file(s), +{}/-{}{}) · verdict: {}{}{}{}\n",
        p.bold,
        p.reset,
        report.source,
        r.files_changed,
        r.lines_added,
        r.lines_removed,
        extra_str,
        p.bold,
        v_color,
        verdict,
        p.reset
    );

    if report.findings.is_empty() {
        out.push_str(
            "\n  No secrets, new deps, weakened tests, unsafe patterns, or debug leftovers found.\n",
        );
    } else {
        for (sev, label, color) in [
            (Severity::Critical, "Critical", p.red),
            (Severity::High, "High", p.red),
            (Severity::Warn, "Warnings", p.yellow),
        ] {
            let group: Vec<&ReviewFinding> = report
                .findings
                .iter()
                .filter(|f| f.severity == sev)
                .collect();
            if group.is_empty() {
                continue;
            }
            out.push_str(&format!(
                "\n{}{}{} ({}){}\n",
                p.bold,
                color,
                label,
                group.len(),
                p.reset
            ));
            let limit = if max_findings == 0 {
                group.len()
            } else {
                max_findings
            };
            for f in group.iter().take(limit) {
                let loc = match f.line {
                    Some(ln) => format!("{}:{ln}", f.file),
                    None => f.file.clone(),
                };
                out.push_str(&format!(
                    "  {}[{:<11}]{} {}  {}\n",
                    p.dim, f.category, p.reset, loc, f.message
                ));
                if let Some(ref snip) = f.snippet {
                    out.push_str(&format!("                {}{}{}\n", p.dim, snip, p.reset));
                }
            }
            if group.len() > limit {
                out.push_str(&format!(
                    "  ... {} more {label} finding(s) (pass --max-findings 0 to show all)\n",
                    group.len() - limit
                ));
            }
        }
    }

    // Compact blast-radius summary
    out.push_str(&format!("\n{}Blast Radius{}\n", p.bold, p.reset));
    out.push_str(&format!(
        "  Files:        {} total ({} source, {} test)\n",
        r.files_changed, r.source_files_changed, r.test_files_changed
    ));
    if !r.public_added.is_empty() || !r.public_removed.is_empty() {
        out.push_str(&format!(
            "  Public API:   +{} added, -{} removed\n",
            r.public_added.len(),
            r.public_removed.len()
        ));
    }
    if !r.deps_added.is_empty() {
        let names: Vec<&str> = r
            .deps_added
            .iter()
            .take(8)
            .map(|(_, d)| d.as_str())
            .collect();
        out.push_str(&format!(
            "  Dependencies: +{} ({})\n",
            r.deps_added.len(),
            names.join(", ")
        ));
    }
    if r.tests_added > 0 || r.tests_removed > 0 || r.tests_skipped > 0 {
        out.push_str(&format!(
            "  Tests:        +{} added, -{} removed, {} skipped/ignored\n",
            r.tests_added, r.tests_removed, r.tests_skipped
        ));
    }
    if report.max_severity().is_some_and(|s| s >= Severity::High) {
        out.push_str(
            "\nNext: review Critical/High items before committing (use `--strict` in pre-commit/CI).\n",
        );
    }
    out
}

fn render_json(report: &ReviewReport) -> String {
    let r = &report.radius;
    let findings: Vec<_> = report
        .findings
        .iter()
        .map(|f| {
            json!({
                "severity": f.severity.as_str(),
                "category": f.category,
                "file": f.file,
                "line": f.line,
                "message": f.message,
                "snippet": f.snippet,
            })
        })
        .collect();
    serde_json::to_string_pretty(&json!({
        "source": report.source,
        "verdict": report.verdict(),
        "blast_radius": {
            "files_changed": r.files_changed,
            "source_files_changed": r.source_files_changed,
            "test_files_changed": r.test_files_changed,
            "lockfiles_ignored": r.lockfiles_ignored,
            "generated_ignored": r.generated_ignored,
            "binary_files": r.binary_files,
            "lines_added": r.lines_added,
            "lines_removed": r.lines_removed,
            "deps_added": r.deps_added,
            "public_added": r.public_added,
            "public_removed": r.public_removed,
            "tests_added": r.tests_added,
            "tests_removed": r.tests_removed,
            "tests_skipped": r.tests_skipped,
        },
        "findings": findings,
    }))
    .unwrap_or_else(|_| "{}".to_string())
}
