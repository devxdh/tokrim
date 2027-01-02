//! Local read-only audit (`tkr audit`) that tests `tkr` on the current repo.
//!
//! Default mode runs fast, side-effect-free commands (`git`, `ls`, `find`, `rg`/`grep`)
//! and compares raw bytes against `tkr`'s real transformers without writing `.raw`
//! spill files or touching `stats.tsv`.
//!
//! Optional modes:
//! - `--checks`: static linters and typecheckers (`cargo check`, `ruff`, `mypy`, `go vet`, `tsc`, `eslint`, `oxlint`, `biome`)
//! - `--with-tests`: test suites (`cargo test`, `pytest`, `go test`, `npm test`) — runs repo code
//! - `--online`: read-only remote/daemon tools (`gh`, `docker`, `kubectl`)
//! - `--file <path>`: score an existing log/JSON/HTML file with no command execution
//! - `-- <cmd...>`: test-drive any single command side-by-side (`raw` vs `tkr`)
//! - `--share`: print a copy-pasteable Markdown summary table

use std::io::{self, IsTerminal};
use std::path::PathBuf;

use crate::router::TargetTool;
use crate::stats::{self, RateSpec};
use crate::ui;

mod exec;
mod plan;
mod render;

pub use exec::{run_audit_in_dir, run_audit_with_options};
pub use plan::{RepoSignals, detect_project_kinds};
pub use render::{render_human, render_json, render_share_markdown};

use exec::run_audit_with_progress;

pub(super) const DEFAULT_READONLY_TIMEOUT_SECS: u64 = 5;
pub(super) const DEFAULT_CHECK_TIMEOUT_SECS: u64 = 30;
pub(super) const DEFAULT_TEST_TIMEOUT_SECS: u64 = 60;
pub(super) const DEFAULT_ONLINE_TIMEOUT_SECS: u64 = 10;
pub(super) const SAMPLE_MAX_LINES: usize = 8;
pub(super) const SAMPLE_MAX_CHARS: usize = 100;

/// Options parsed from `tkr audit [args...]`.
#[derive(Debug, Clone)]
pub struct AuditOptions {
    pub dir: PathBuf,
    pub checks: bool,
    pub with_tests: bool,
    pub online: bool,
    pub sample: bool,
    pub share: bool,
    pub json: bool,
    pub no_color: bool,
    pub out_path: Option<PathBuf>,
    pub rate: RateSpec,
    pub timeout_secs: Option<u64>,
    pub file: Option<PathBuf>,
    pub custom_cmd: Option<Vec<String>>,
}

/// One planned command in an audit run.
#[derive(Debug, Clone)]
pub(super) struct PlannedCmd {
    label: String,
    tool: TargetTool,
    args: Vec<String>,
    /// Optional env vars (used for cache-free runs like `PYTHONDONTWRITEBYTECODE=1`).
    env: Vec<(&'static str, &'static str)>,
    /// True for tools whose useful output often goes to stderr (cargo, go, pytest, etc.).
    include_stderr: bool,
    /// Per-command default timeout in seconds.
    default_timeout_secs: u64,
    /// True if the tool may still write local build/cache dirs (e.g. `cargo` -> `target/`).
    may_write_cache: bool,
}

/// Result of running one audited command or file replay.
#[derive(Debug, Clone)]
pub struct AuditEntry {
    pub label: String,
    pub tool: String,
    pub raw_bytes: usize,
    pub compacted_bytes: usize,
    pub exit_code: i32,
    pub duration_ms: u64,
    pub kept_note: String,
    pub raw_sample: String,
    pub compacted_sample: String,
}

/// A command or tool that was not run during the audit.
#[derive(Debug, Clone)]
pub struct SkippedEntry {
    pub label: String,
    pub reason: String,
}

/// Full result of an audit run.
#[derive(Debug, Clone)]
pub struct AuditReport {
    pub dir: PathBuf,
    pub mode_label: String,
    pub detected: Vec<String>,
    pub with_tests: bool,
    pub checks: bool,
    pub online: bool,
    pub may_write_cache_tools: Vec<String>,
    pub elapsed_ms: u64,
    pub rate: RateSpec,
    pub entries: Vec<AuditEntry>,
    pub skipped: Vec<SkippedEntry>,
    pub also_available: Vec<String>,
}

/// Entrypoint for `tkr audit`.
pub fn run_audit(args: &[String]) -> i32 {
    if args
        .iter()
        .take_while(|a| a.as_str() != "--")
        .any(|a| a == "--help" || a == "-h")
    {
        print_help();
        return 0;
    }

    let opts = match parse_args(args) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("tkr audit: {msg}");
            return 2;
        }
    };

    if opts.file.is_none() && !opts.dir.is_dir() {
        eprintln!(
            "tkr audit: directory does not exist: {}",
            opts.dir.display()
        );
        return 2;
    }

    let show_spinner = !opts.json
        && !opts.no_color
        && (opts.checks || opts.with_tests || opts.online || opts.custom_cmd.is_some());
    let spinner = ui::Spinner::start("Running tkr audit...", show_spinner);
    let report = run_audit_with_progress(&opts, |step| {
        spinner.set_message(format!("Running tkr audit ({step})..."));
    });
    spinner.stop();
    let show_sample = opts.sample || opts.file.is_some() || opts.custom_cmd.is_some();

    let output = if opts.json {
        format!("{}\n", render_json(&report, show_sample))
    } else if opts.share {
        render_share_markdown(&report)
    } else {
        let use_color = opts.out_path.is_none()
            && !opts.no_color
            && io::stdout().is_terminal()
            && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
        render_human(&report, show_sample, use_color)
    };

    if let Some(ref path) = opts.out_path {
        if let Err(e) = std::fs::write(path, &output) {
            eprintln!("tkr audit: failed to write {}: {e}", path.display());
            return 1;
        }
        println!("Saved audit report to {}", path.display());
    } else {
        print!("{output}");
    }

    0
}

fn print_help() {
    println!(
        "Usage:\n  \
           tkr audit [path] [--checks] [--with-tests] [--online] [--sample] [--share] [--out <path>] [--rate <$/1M|preset>] [--timeout <secs>] [--json] [--no-color]\n  \
           tkr audit --file <path> [--rate <$/1M|preset>] [--share] [--out <path>] [--json] [--no-color]\n  \
           tkr audit -- <command> [args...]\n\n\
         Runs fast read-only commands on a local repo and shows how much output tkr cuts.\n\
         Default mode does not write files, create caches, or change stats.tsv.\n\n\
         Options:\n  \
           --checks          Also run static linters/typecheckers (cargo check, ruff, mypy, go vet, tsc, eslint, oxlint, biome)\n  \
           --with-tests      Also run detected test suites (runs repo code; may write caches like target/)\n  \
           --online          Also run read-only remote/daemon tools if installed (gh, docker, kubectl)\n  \
           --file <path>     Measure compaction on a saved log, JSON, or HTML file\n  \
           --sample          Show a short before/after snippet of the biggest saver\n  \
           --share           Print a copy-pasteable Markdown summary table\n  \
           --out <path>      Save the report to a file (works with --share, --json, or plain text)\n  \
           --rate <val>      Uncached $/1M input tokens or preset (helium, sonnet, opus, etc.)\n  \
           --timeout <secs>  Override per-command timeout in seconds\n  \
           --json            Print machine-readable JSON output\n  \
           --no-color        Disable terminal colors\n  \
           -- <cmd...>       Test-drive any single command side-by-side (raw vs tkr)\n  \
           -h, --help        Print help"
    );
}

fn parse_timeout(val: &str) -> Result<u64, String> {
    let secs: u64 = val
        .parse()
        .map_err(|_| format!("invalid --timeout value '{val}' (expected seconds)"))?;
    if secs == 0 {
        return Err("--timeout must be at least 1 second".to_string());
    }
    Ok(secs)
}

fn parse_args(args: &[String]) -> Result<AuditOptions, String> {
    let mut dir = std::env::current_dir().map_err(|e| format!("cannot read current dir: {e}"))?;
    let mut checks = false;
    let mut with_tests = false;
    let mut online = false;
    let mut sample = false;
    let mut share = false;
    let mut json = false;
    let mut no_color = false;
    let mut out_path = None;
    let mut timeout_secs = None;
    let mut rate = RateSpec::default();
    let mut file = None;
    let mut custom_cmd = None;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            let rest = &args[i + 1..];
            if rest.is_empty() {
                return Err("expected a command after '--'".to_string());
            }
            custom_cmd = Some(rest.to_vec());
            break;
        }
        match arg {
            "--checks" => checks = true,
            "--with-tests" => with_tests = true,
            "--online" => online = true,
            "--sample" => sample = true,
            "--share" => share = true,
            "--json" => json = true,
            "--no-color" => no_color = true,
            "--out" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value for --out".to_string())?;
                out_path = Some(PathBuf::from(val));
                i += 1;
            }
            "--file" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value for --file".to_string())?;
                file = Some(PathBuf::from(val));
                i += 1;
            }
            "--rate" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value for --rate".to_string())?;
                rate = stats::parse_rate(val)?;
                i += 1;
            }
            "--timeout" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value for --timeout".to_string())?;
                timeout_secs = Some(parse_timeout(val)?);
                i += 1;
            }
            _ if arg.starts_with("--out=") => {
                out_path = Some(PathBuf::from(&arg["--out=".len()..]));
            }
            _ if arg.starts_with("--file=") => {
                file = Some(PathBuf::from(&arg["--file=".len()..]));
            }
            _ if arg.starts_with("--rate=") => {
                rate = stats::parse_rate(&arg["--rate=".len()..])?;
            }
            _ if arg.starts_with("--timeout=") => {
                timeout_secs = Some(parse_timeout(&arg["--timeout=".len()..])?);
            }
            _ if arg.starts_with('-') => {
                let flags = [
                    "--checks",
                    "--with-tests",
                    "--online",
                    "--sample",
                    "--share",
                    "--out",
                    "--file",
                    "--rate",
                    "--timeout",
                    "--json",
                    "--no-color",
                    "--help",
                ];
                if let Some(sug) = ui::did_you_mean(arg, &flags) {
                    return Err(format!("unknown option '{arg}'. Did you mean '{sug}'?"));
                }
                return Err(format!("unknown option '{arg}'"));
            }
            path_arg => {
                dir = PathBuf::from(path_arg);
            }
        }
        i += 1;
    }

    if file.is_some() && custom_cmd.is_some() {
        return Err("cannot combine --file with '-- <command>'".to_string());
    }

    Ok(AuditOptions {
        dir,
        checks,
        with_tests,
        online,
        sample,
        share,
        json,
        no_color,
        out_path,
        rate,
        timeout_secs,
        file,
        custom_cmd,
    })
}
