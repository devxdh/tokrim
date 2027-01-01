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

use std::collections::BTreeSet;
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::router::{self, Pipeline, TargetTool};
use crate::runner;
use crate::stats::{self, RateSpec};
use crate::transformer;
use crate::ui;

const DEFAULT_READONLY_TIMEOUT_SECS: u64 = 5;
const DEFAULT_CHECK_TIMEOUT_SECS: u64 = 30;
const DEFAULT_TEST_TIMEOUT_SECS: u64 = 60;
const DEFAULT_ONLINE_TIMEOUT_SECS: u64 = 10;
const SAMPLE_MAX_LINES: usize = 8;
const SAMPLE_MAX_CHARS: usize = 100;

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
struct PlannedCmd {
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

/// Signals discovered from project files without running any repo code.
#[derive(Debug, Default, Clone)]
pub struct RepoSignals {
    pub git: bool,
    pub is_github: bool,
    pub is_gitlab: bool,
    pub gh_actions: bool,
    pub rust: bool,
    pub python: bool,
    pub python_ruff: bool,
    pub python_mypy: bool,
    pub python_pytest: bool,
    pub js_ts: bool,
    pub typescript: bool,
    pub bun: bool,
    pub has_npm_test: bool,
    pub eslint: bool,
    pub oxlint: bool,
    pub biome: bool,
    pub prettier: bool,
    pub vitest: bool,
    pub jest: bool,
    pub go: bool,
    pub golangci_lint: bool,
    pub docker: bool,
    pub k8s: bool,
    pub terraform: bool,
    pub cpp: bool,
    pub make: bool,
    pub jvm: bool,
}

impl RepoSignals {
    /// Inspects standard project files and directories in `dir`.
    pub fn detect(dir: &Path) -> Self {
        let git_entry = dir.join(".git");
        let mut s = Self {
            git: git_entry.exists(),
            ..Default::default()
        };
        if s.git {
            // Support both regular `.git/` directories and `.git` worktree/submodule files.
            let cfg_path = if git_entry.is_dir() {
                Some(git_entry.join("config"))
            } else {
                std::fs::read_to_string(&git_entry)
                    .ok()
                    .and_then(|c| {
                        c.lines()
                            .find_map(|l| l.trim().strip_prefix("gitdir:").map(str::trim))
                            .map(|gd| {
                                let p = Path::new(gd);
                                if p.is_absolute() {
                                    p.to_path_buf()
                                } else {
                                    dir.join(p)
                                }
                            })
                    })
                    .map(|gd| gd.join("config"))
            };
            if let Some(cfg_p) = cfg_path
                && let Ok(cfg) = std::fs::read_to_string(cfg_p)
            {
                let lower = cfg.to_ascii_lowercase();
                s.is_github = lower.contains("github.com");
                s.is_gitlab = lower.contains("gitlab.com");
            }
        }
        s.gh_actions = dir.join(".github").join("workflows").is_dir();
        s.rust = dir.join("Cargo.toml").exists();

        let pyproject_text = std::fs::read_to_string(dir.join("pyproject.toml")).ok();
        s.python = pyproject_text.is_some()
            || dir.join("pytest.ini").exists()
            || dir.join("setup.py").exists()
            || dir.join("requirements.txt").exists();
        if s.python {
            let py_lower = pyproject_text
                .as_deref()
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            s.python_ruff = py_lower.contains("[tool.ruff]")
                || dir.join("ruff.toml").exists()
                || dir.join(".ruff.toml").exists();
            s.python_mypy = py_lower.contains("[tool.mypy]")
                || dir.join("mypy.ini").exists()
                || dir.join(".mypy.ini").exists();
            s.python_pytest = py_lower.contains("[tool.pytest")
                || dir.join("pytest.ini").exists()
                || dir.join("conftest.py").exists()
                || dir.join("tests").is_dir();
        }

        s.typescript = dir.join("tsconfig.json").exists();
        s.bun = dir.join("bun.lock").exists() || dir.join("bun.lockb").exists();
        if let Ok(pkg_text) = std::fs::read_to_string(dir.join("package.json")) {
            s.js_ts = true;
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&pkg_text) {
                if let Some(test_cmd) = val
                    .get("scripts")
                    .and_then(|sc| sc.get("test"))
                    .and_then(|v| v.as_str())
                {
                    s.has_npm_test =
                        !test_cmd.trim().is_empty() && !test_cmd.contains("no test specified");
                }
                let has_dep = |name: &str| {
                    val.get("dependencies").and_then(|d| d.get(name)).is_some()
                        || val
                            .get("devDependencies")
                            .and_then(|d| d.get(name))
                            .is_some()
                };
                s.eslint = has_dep("eslint");
                s.oxlint = has_dep("oxlint");
                s.biome = has_dep("@biomejs/biome");
                s.prettier = has_dep("prettier");
                s.vitest = has_dep("vitest");
                s.jest = has_dep("jest");
            }
        }
        s.eslint = s.eslint
            || dir.join("eslint.config.js").exists()
            || dir.join("eslint.config.mjs").exists()
            || dir.join("eslint.config.ts").exists()
            || dir.join(".eslintrc.json").exists()
            || dir.join(".eslintrc.js").exists();
        s.oxlint = s.oxlint || dir.join(".oxlintrc.json").exists();
        s.biome = s.biome || dir.join("biome.json").exists() || dir.join("biome.jsonc").exists();
        s.prettier = s.prettier
            || dir.join(".prettierrc").exists()
            || dir.join(".prettierrc.json").exists()
            || dir.join("prettier.config.js").exists();
        s.vitest = s.vitest
            || dir.join("vitest.config.ts").exists()
            || dir.join("vitest.config.js").exists();
        s.jest =
            s.jest || dir.join("jest.config.js").exists() || dir.join("jest.config.ts").exists();

        s.go = dir.join("go.mod").exists();
        s.golangci_lint = dir.join(".golangci.yml").exists() || dir.join(".golangci.yaml").exists();

        s.docker = dir.join("Dockerfile").exists()
            || dir.join("Containerfile").exists()
            || dir.join("docker-compose.yml").exists()
            || dir.join("docker-compose.yaml").exists()
            || dir.join("compose.yml").exists()
            || dir.join("compose.yaml").exists();

        s.k8s = dir.join("Chart.yaml").exists()
            || dir.join("kustomization.yaml").exists()
            || dir.join("kustomization.yml").exists()
            || dir.join("k8s").is_dir()
            || dir.join("kubernetes").is_dir()
            || dir.join("helm").is_dir()
            || dir.join("charts").is_dir();

        s.terraform = dir.join(".terraform").is_dir()
            || std::fs::read_dir(dir).ok().is_some_and(|entries| {
                entries.flatten().any(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|ext| ext == "tf" || ext == "tofu")
                })
            });

        s.cpp = dir.join("CMakeLists.txt").exists();
        s.make = dir.join("Makefile").exists() || dir.join("GNUmakefile").exists();
        s.jvm = dir.join("pom.xml").exists()
            || dir.join("build.gradle").exists()
            || dir.join("build.gradle.kts").exists();
        s
    }

    /// Returns short project-kind labels for the header and JSON output.
    pub fn kind_labels(&self) -> Vec<String> {
        let mut kinds = Vec::new();
        if self.git {
            kinds.push("git".to_string());
        }
        if self.rust {
            kinds.push("rust".to_string());
        }
        if self.python {
            kinds.push("python".to_string());
        }
        if self.js_ts {
            kinds.push("js/ts".to_string());
        }
        if self.typescript {
            kinds.push("typescript".to_string());
        }
        if self.go {
            kinds.push("go".to_string());
        }
        if self.docker {
            kinds.push("docker".to_string());
        }
        if self.k8s {
            kinds.push("k8s".to_string());
        }
        if self.terraform {
            kinds.push("terraform".to_string());
        }
        if self.cpp {
            kinds.push("c/c++".to_string());
        }
        if self.jvm {
            kinds.push("jvm".to_string());
        }
        kinds
    }
}

/// Detects project types present in `dir`.
pub fn detect_project_kinds(dir: &Path) -> Vec<String> {
    RepoSignals::detect(dir).kind_labels()
}

fn s(items: &[&str]) -> Vec<String> {
    items.iter().map(|v| (*v).to_string()).collect()
}

fn build_plan(
    dir: &Path,
    sig: &RepoSignals,
    opts: &AuditOptions,
) -> (Vec<PlannedCmd>, Vec<SkippedEntry>) {
    let mut cmds = Vec::new();
    let mut skipped = Vec::new();

    if sig.git {
        cmds.push(PlannedCmd {
            label: "git status".to_string(),
            tool: TargetTool::Git,
            args: s(&["status"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
        cmds.push(PlannedCmd {
            label: "git log -n 40".to_string(),
            tool: TargetTool::Git,
            args: s(&["log", "-n", "40"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
        cmds.push(PlannedCmd {
            label: "git diff".to_string(),
            tool: TargetTool::Git,
            args: s(&["diff"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
        cmds.push(PlannedCmd {
            label: "git show HEAD".to_string(),
            tool: TargetTool::Git,
            args: s(&["show", "HEAD"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
    } else {
        skipped.push(SkippedEntry {
            label: "git".to_string(),
            reason: "not a git repo".to_string(),
        });
    }

    cmds.push(PlannedCmd {
        label: "ls -la".to_string(),
        tool: TargetTool::Ls,
        args: s(&["-la"]),
        env: vec![],
        include_stderr: false,
        default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
        may_write_cache: false,
    });
    // On Windows, `C:\Windows\System32\find.exe` is a text search utility, not GNU find.
    let find_is_system32 = cfg!(windows)
        && runner::find_upstream_binary("find").is_some_and(|p| {
            p.to_string_lossy()
                .to_ascii_lowercase()
                .contains("system32")
        });
    if !find_is_system32 {
        cmds.push(PlannedCmd {
            label: "find . -maxdepth 4".to_string(),
            tool: TargetTool::Find,
            args: s(&[".", "-maxdepth", "4"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }

    if runner::find_upstream_binary("rg").is_some() {
        cmds.push(PlannedCmd {
            label: "rg -n (functions/classes)".to_string(),
            tool: TargetTool::Rg,
            args: s(&["-n", r"\b(fn|def|func|class)\b"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
    } else {
        cmds.push(PlannedCmd {
            label: "grep -rn (functions/classes)".to_string(),
            tool: TargetTool::Grep,
            args: s(&["-rnE", r"\b(fn|def|func|class)\b", "."]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }

    // Static checks / linters (--checks)
    let mut check_candidates = Vec::new();
    if sig.rust {
        let check_args = if dir.join("Cargo.lock").exists() {
            s(&["check", "--locked"])
        } else {
            s(&["check"])
        };
        check_candidates.push(PlannedCmd {
            label: "cargo check".to_string(),
            tool: TargetTool::Cargo,
            args: check_args,
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
            may_write_cache: true,
        });
    }
    if sig.python {
        if sig.python_ruff && runner::find_upstream_binary("ruff").is_some() {
            check_candidates.push(PlannedCmd {
                label: "ruff check --no-cache .".to_string(),
                tool: TargetTool::Ruff,
                args: s(&["check", "--no-cache", "."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
        if sig.python_mypy && runner::find_upstream_binary("mypy").is_some() {
            check_candidates.push(PlannedCmd {
                label: "mypy --no-incremental .".to_string(),
                tool: TargetTool::Mypy,
                args: s(&["--no-incremental", "."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
    }
    if sig.go {
        check_candidates.push(PlannedCmd {
            label: "go vet ./...".to_string(),
            tool: TargetTool::Go,
            args: s(&["vet", "./..."]),
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.typescript && runner::find_upstream_binary("tsc").is_some() {
        check_candidates.push(PlannedCmd {
            label: "tsc --noEmit".to_string(),
            tool: TargetTool::Tsc,
            args: s(&["--noEmit"]),
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.js_ts {
        if sig.oxlint && runner::find_upstream_binary("oxlint").is_some() {
            check_candidates.push(PlannedCmd {
                label: "oxlint .".to_string(),
                tool: TargetTool::Oxlint,
                args: s(&["."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
        if sig.eslint && runner::find_upstream_binary("eslint").is_some() {
            check_candidates.push(PlannedCmd {
                label: "eslint .".to_string(),
                tool: TargetTool::Eslint,
                args: s(&["."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
        if sig.biome && runner::find_upstream_binary("biome").is_some() {
            check_candidates.push(PlannedCmd {
                label: "biome check .".to_string(),
                tool: TargetTool::Biome,
                args: s(&["check", "."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
    }

    if opts.checks {
        cmds.extend(check_candidates);
    } else {
        for cand in check_candidates {
            skipped.push(SkippedEntry {
                label: cand.label,
                reason: "skipped by default (pass --checks)".to_string(),
            });
        }
    }

    // Test suites (--with-tests)
    let mut test_candidates = Vec::new();
    if sig.rust {
        let test_args = if dir.join("Cargo.lock").exists() {
            s(&["test", "--locked"])
        } else {
            s(&["test"])
        };
        test_candidates.push(PlannedCmd {
            label: "cargo test".to_string(),
            tool: TargetTool::Cargo,
            args: test_args,
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_TEST_TIMEOUT_SECS,
            may_write_cache: true,
        });
    }
    if sig.python && sig.python_pytest {
        test_candidates.push(PlannedCmd {
            label: "pytest".to_string(),
            tool: TargetTool::Pytest,
            args: s(&["-p", "no:cacheprovider"]),
            env: vec![("PYTHONDONTWRITEBYTECODE", "1")],
            include_stderr: true,
            default_timeout_secs: DEFAULT_TEST_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.go {
        test_candidates.push(PlannedCmd {
            label: "go test ./...".to_string(),
            tool: TargetTool::Go,
            args: s(&["test", "./..."]),
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_TEST_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.js_ts && sig.has_npm_test {
        test_candidates.push(PlannedCmd {
            label: "npm test".to_string(),
            tool: TargetTool::Npm,
            args: s(&["test"]),
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_TEST_TIMEOUT_SECS,
            may_write_cache: true,
        });
    }

    if opts.with_tests {
        cmds.extend(test_candidates);
    } else {
        for cand in test_candidates {
            skipped.push(SkippedEntry {
                label: cand.label,
                reason: "skipped by default (pass --with-tests)".to_string(),
            });
        }
    }

    // Online / daemon read-only tools (--online) — only when the repo actually uses them
    let mut online_candidates = Vec::new();
    if (sig.is_github || sig.gh_actions) && runner::find_upstream_binary("gh").is_some() {
        online_candidates.push(PlannedCmd {
            label: "gh pr list".to_string(),
            tool: TargetTool::Gh,
            args: s(&["pr", "list", "--limit", "20"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
        online_candidates.push(PlannedCmd {
            label: "gh run list".to_string(),
            tool: TargetTool::Gh,
            args: s(&["run", "list", "--limit", "20"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.docker && runner::find_upstream_binary("docker").is_some() {
        online_candidates.push(PlannedCmd {
            label: "docker ps".to_string(),
            tool: TargetTool::Docker,
            args: s(&["ps"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
        online_candidates.push(PlannedCmd {
            label: "docker images".to_string(),
            tool: TargetTool::Docker,
            args: s(&["images"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.k8s && runner::find_upstream_binary("kubectl").is_some() {
        online_candidates.push(PlannedCmd {
            label: "kubectl get pods".to_string(),
            tool: TargetTool::Kubectl,
            args: s(&["get", "pods"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }

    if opts.online {
        cmds.extend(online_candidates);
    } else {
        for cand in online_candidates {
            skipped.push(SkippedEntry {
                label: cand.label,
                reason: "skipped by default (pass --online)".to_string(),
            });
        }
    }

    (cmds, skipped)
}

fn find_also_available(sig: &RepoSignals, ran_or_skipped: &BTreeSet<String>) -> Vec<String> {
    let mut relevant: Vec<&str> = Vec::new();
    if sig.is_gitlab {
        relevant.push("glab");
    }
    if sig.terraform {
        relevant.push("terraform");
        relevant.push("tofu");
    }
    if sig.golangci_lint {
        relevant.push("golangci-lint");
    }
    if sig.vitest {
        relevant.push("vitest");
    }
    if sig.jest {
        relevant.push("jest");
    }
    if sig.bun {
        relevant.push("bun");
    }
    if sig.prettier {
        relevant.push("prettier");
    }
    if sig.jvm {
        relevant.push("mvn");
        relevant.push("gradle");
    }
    if sig.cpp {
        relevant.push("ctest");
        relevant.push("ninja");
    }
    if sig.make {
        relevant.push("make");
    }

    relevant
        .into_iter()
        .filter(|name| {
            !ran_or_skipped.contains(*name) && runner::find_upstream_binary(name).is_some()
        })
        .map(str::to_string)
        .collect()
}

/// Runs the audit for any mode (`dir` scan, `--file`, or `-- <cmd...>`).
pub fn run_audit_with_options(opts: &AuditOptions) -> AuditReport {
    run_audit_with_progress(opts, |_| {})
}

fn run_audit_with_progress(opts: &AuditOptions, on_step: impl Fn(&str)) -> AuditReport {
    if let Some(ref file_path) = opts.file {
        return run_file_audit(file_path, opts);
    }
    if let Some(ref custom) = opts.custom_cmd {
        on_step(&custom.join(" "));
        return run_custom_cmd_audit(custom, opts);
    }
    run_audit_in_dir_with_progress(opts, on_step)
}

fn run_file_audit(path: &Path, opts: &AuditOptions) -> AuditReport {
    let start = Instant::now();
    let label = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let mut entries = Vec::new();
    let mut skipped = Vec::new();

    match std::fs::read(path) {
        Ok(mut raw) => {
            if raw.is_empty() {
                skipped.push(SkippedEntry {
                    label,
                    reason: "file is empty".to_string(),
                });
            } else {
                if raw.len() > runner::MAX_CAPTURE_BYTES {
                    raw.truncate(runner::MAX_CAPTURE_BYTES);
                }
                let pipeline = router::sniff_pipe_pipeline(&[], &raw);
                let (compacted, _) = transformer::transform_only(pipeline, "pipe", &[], &raw);
                let kept_note = summarize_kept("pipe", pipeline, &raw, &compacted, 0);
                entries.push(AuditEntry {
                    label,
                    tool: "pipe".to_string(),
                    raw_bytes: raw.len(),
                    compacted_bytes: compacted.len(),
                    exit_code: 0,
                    duration_ms: start.elapsed().as_millis() as u64,
                    kept_note,
                    raw_sample: take_sample(&raw),
                    compacted_sample: take_sample(&compacted),
                });
            }
        }
        Err(e) => {
            skipped.push(SkippedEntry {
                label,
                reason: format!("cannot read file: {e}"),
            });
        }
    }

    AuditReport {
        dir: path.to_path_buf(),
        mode_label: "file replay".to_string(),
        detected: vec!["file".to_string()],
        with_tests: false,
        checks: false,
        online: false,
        may_write_cache_tools: vec![],
        elapsed_ms: start.elapsed().as_millis() as u64,
        rate: opts.rate.clone(),
        entries,
        skipped,
        also_available: vec![],
    }
}

fn run_custom_cmd_audit(custom: &[String], opts: &AuditOptions) -> AuditReport {
    let start = Instant::now();
    let cmd_name = custom[0].as_str();
    let cmd_args = custom[1..].to_vec();
    let label = custom.join(" ");
    let mut entries = Vec::new();
    let mut skipped = Vec::new();

    let Some(bin) = runner::resolve_upstream_binary(cmd_name) else {
        skipped.push(SkippedEntry {
            label,
            reason: "not installed".to_string(),
        });
        return AuditReport {
            dir: opts.dir.clone(),
            mode_label: "single command".to_string(),
            detected: vec![],
            with_tests: false,
            checks: false,
            online: false,
            may_write_cache_tools: vec![],
            elapsed_ms: start.elapsed().as_millis() as u64,
            rate: opts.rate.clone(),
            entries,
            skipped,
            also_available: vec![],
        };
    };

    let tool_opt = match TargetTool::from_name(cmd_name) {
        TargetTool::Unknown => None,
        t => Some(t),
    };
    let timeout_secs = opts.timeout_secs.unwrap_or(DEFAULT_TEST_TIMEOUT_SECS);
    match run_with_timeout(
        &bin,
        &cmd_args,
        &opts.dir,
        &[],
        Duration::from_secs(timeout_secs),
    ) {
        Ok(out) => {
            let include_stderr = !out.stderr.is_empty();
            let raw = combine_streams(out.stdout, out.stderr, include_stderr);
            if raw.is_empty() {
                skipped.push(SkippedEntry {
                    label,
                    reason: format!("no output (exit {})", out.exit_code),
                });
            } else {
                let (pipeline, tool_label) = match tool_opt {
                    Some(t) if router::should_bypass(t, &cmd_args) => {
                        (Pipeline::Passthrough, t.as_str())
                    }
                    Some(t) => (router::select_pipeline(t, &cmd_args, &raw), t.as_str()),
                    None => (router::sniff_pipe_pipeline(&[], &raw), "pipe"),
                };
                let (compacted, _) =
                    transformer::transform_only(pipeline, tool_label, &cmd_args, &raw);
                let kept_note =
                    summarize_kept(tool_label, pipeline, &raw, &compacted, out.exit_code);
                entries.push(AuditEntry {
                    label,
                    tool: tool_label.to_string(),
                    raw_bytes: raw.len(),
                    compacted_bytes: compacted.len(),
                    exit_code: out.exit_code,
                    duration_ms: out.duration_ms,
                    kept_note,
                    raw_sample: take_sample(&raw),
                    compacted_sample: take_sample(&compacted),
                });
            }
        }
        Err(RunError::TimedOut) => {
            skipped.push(SkippedEntry {
                label,
                reason: format!("timed out after {timeout_secs}s"),
            });
        }
        Err(RunError::Io(msg)) => {
            skipped.push(SkippedEntry { label, reason: msg });
        }
    }

    AuditReport {
        dir: opts.dir.clone(),
        mode_label: "single command".to_string(),
        detected: vec![],
        with_tests: false,
        checks: false,
        online: false,
        may_write_cache_tools: vec![],
        elapsed_ms: start.elapsed().as_millis() as u64,
        rate: opts.rate.clone(),
        entries,
        skipped,
        also_available: vec![],
    }
}

/// Runs the directory audit in `opts.dir` and returns the collected report.
pub fn run_audit_in_dir(opts: &AuditOptions) -> AuditReport {
    run_audit_in_dir_with_progress(opts, |_| {})
}

fn run_audit_in_dir_with_progress(opts: &AuditOptions, on_step: impl Fn(&str)) -> AuditReport {
    let start = Instant::now();
    let sig = RepoSignals::detect(&opts.dir);
    let detected = sig.kind_labels();
    let (cmds, mut skipped) = build_plan(&opts.dir, &sig, opts);
    let total_cmds = cmds.len();
    let mut entries = Vec::new();
    let mut seen_tools = BTreeSet::new();
    let mut may_write_cache_tools = Vec::new();

    for (idx, cmd) in cmds.into_iter().enumerate() {
        on_step(&format!("{}/{total_cmds}: {}", idx + 1, cmd.label));
        seen_tools.insert(cmd.tool.as_str().to_string());
        let Some(bin) = runner::find_upstream_binary(cmd.tool.as_str()) else {
            skipped.push(SkippedEntry {
                label: cmd.label,
                reason: "not installed".to_string(),
            });
            continue;
        };

        if cmd.may_write_cache && !may_write_cache_tools.contains(&cmd.tool.as_str().to_string()) {
            may_write_cache_tools.push(cmd.tool.as_str().to_string());
        }

        let timeout_secs = opts.timeout_secs.unwrap_or(cmd.default_timeout_secs);
        match run_with_timeout(
            &bin,
            &cmd.args,
            &opts.dir,
            &cmd.env,
            Duration::from_secs(timeout_secs),
        ) {
            Ok(out) => {
                let raw = combine_streams(out.stdout, out.stderr, cmd.include_stderr);
                if raw.is_empty() {
                    let reason = if cmd.label == "git diff" {
                        "clean working tree".to_string()
                    } else if out.exit_code != 0 {
                        format!("no output (exit {})", out.exit_code)
                    } else {
                        "no output".to_string()
                    };
                    skipped.push(SkippedEntry {
                        label: cmd.label,
                        reason,
                    });
                    continue;
                }

                let pipeline = router::select_pipeline(cmd.tool, &cmd.args, &raw);
                let (compacted, _) =
                    transformer::transform_only(pipeline, cmd.tool.as_str(), &cmd.args, &raw);
                let kept_note =
                    summarize_kept(cmd.tool.as_str(), pipeline, &raw, &compacted, out.exit_code);

                entries.push(AuditEntry {
                    label: cmd.label,
                    tool: cmd.tool.as_str().to_string(),
                    raw_bytes: raw.len(),
                    compacted_bytes: compacted.len(),
                    exit_code: out.exit_code,
                    duration_ms: out.duration_ms,
                    kept_note,
                    raw_sample: take_sample(&raw),
                    compacted_sample: take_sample(&compacted),
                });
            }
            Err(RunError::TimedOut) => {
                skipped.push(SkippedEntry {
                    label: cmd.label,
                    reason: format!("timed out after {timeout_secs}s"),
                });
            }
            Err(RunError::Io(msg)) => {
                skipped.push(SkippedEntry {
                    label: cmd.label,
                    reason: msg,
                });
            }
        }
    }

    for item in &skipped {
        if let Some(first) = item.label.split_whitespace().next() {
            seen_tools.insert(first.to_string());
        }
    }

    let mut mode_parts = vec!["read-only"];
    if opts.checks {
        mode_parts.push("checks");
    }
    if opts.with_tests {
        mode_parts.push("tests");
    }
    if opts.online {
        mode_parts.push("online");
    }
    let mode_label = if mode_parts.len() == 1 {
        "read-only, fast".to_string()
    } else {
        mode_parts.join(" + ")
    };

    AuditReport {
        dir: opts.dir.clone(),
        mode_label,
        detected,
        with_tests: opts.with_tests,
        checks: opts.checks,
        online: opts.online,
        may_write_cache_tools,
        elapsed_ms: start.elapsed().as_millis() as u64,
        rate: opts.rate.clone(),
        entries,
        skipped,
        also_available: find_also_available(&sig, &seen_tools),
    }
}

fn combine_streams(stdout: Vec<u8>, stderr: Vec<u8>, include_stderr: bool) -> Vec<u8> {
    if include_stderr && !stderr.is_empty() {
        if stdout.is_empty() {
            stderr
        } else {
            let mut combined = Vec::with_capacity(stdout.len() + 1 + stderr.len());
            combined.extend_from_slice(&stdout);
            if !combined.ends_with(b"\n") {
                combined.push(b'\n');
            }
            combined.extend_from_slice(&stderr);
            combined
        }
    } else {
        stdout
    }
}

/// Builds a short, plain-English note explaining what `tkr` kept or dropped.
fn summarize_kept(
    tool: &str,
    pipeline: Pipeline,
    raw: &[u8],
    compacted: &[u8],
    exit_code: i32,
) -> String {
    let raw_text = String::from_utf8_lossy(raw);
    let comp_text = String::from_utf8_lossy(compacted);
    let raw_lines = raw_text.lines().count();
    let comp_lines = comp_text.lines().count();

    if tool == "find"
        && let Some(first) = comp_text.lines().next()
        && let Some((_, hidden)) = first.split_once("hidden: ")
    {
        return format!("hid {}", hidden.trim_end_matches(':'));
    }

    if tool == "rg" || tool == "grep" {
        return format!("{raw_lines} raw -> {comp_lines} grouped lines");
    }

    if tool == "git" && pipeline == Pipeline::Git {
        if comp_lines == raw_lines && compacted.len() == raw.len() {
            return "unchanged".to_string();
        }
        return format!("{raw_lines} -> {comp_lines} lines (exit {exit_code})");
    }

    if compacted.len() == raw.len() {
        return format!("kept all ({raw_lines} lines, exit {exit_code})");
    }

    let kind = match pipeline {
        Pipeline::Json(_) => "valid JSON",
        Pipeline::Html => "markdown",
        Pipeline::Diff => "source diff",
        Pipeline::Logs => "logs",
        Pipeline::List => "rows",
        Pipeline::Fs => "entries",
        _ => "lines",
    };
    format!("{raw_lines} -> {comp_lines} {kind} (exit {exit_code})")
}

struct CmdCapture {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    exit_code: i32,
    duration_ms: u64,
}

enum RunError {
    TimedOut,
    Io(String),
}

fn read_capped(mut reader: impl Read) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 16_384];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let remaining = runner::MAX_CAPTURE_BYTES.saturating_sub(buf.len());
                if remaining == 0 {
                    // Drain remaining bytes so the child doesn't block on a full pipe.
                    continue;
                }
                let take = n.min(remaining);
                buf.extend_from_slice(&chunk[..take]);
            }
            Err(_) => break,
        }
    }
    buf
}

fn run_with_timeout(
    bin: &Path,
    args: &[String],
    cwd: &Path,
    env: &[(&str, &str)],
    timeout: Duration,
) -> Result<CmdCapture, RunError> {
    let start = Instant::now();
    let mut command = Command::new(bin);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        command.env(k, v);
    }

    let mut child = command
        .spawn()
        .map_err(|e| RunError::Io(format!("failed to start: {e}")))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_handle = thread::spawn(move || stdout_pipe.map(read_capped).unwrap_or_default());
    let err_handle = thread::spawn(move || stderr_pipe.map(read_capped).unwrap_or_default());

    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(RunError::TimedOut);
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(RunError::Io(format!("wait failed: {e}"))),
        }
    };

    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    let exit_code = status.code().unwrap_or(1);

    Ok(CmdCapture {
        stdout,
        stderr,
        exit_code,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}

fn take_sample(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = Vec::new();
    let mut total = 0usize;
    for line in text.lines() {
        total += 1;
        if lines.len() < SAMPLE_MAX_LINES {
            let trimmed: String = if line.chars().count() > SAMPLE_MAX_CHARS {
                let mut s: String = line.chars().take(SAMPLE_MAX_CHARS).collect();
                s.push('…');
                s
            } else {
                line.to_string()
            };
            lines.push(trimmed);
        }
    }
    if total > SAMPLE_MAX_LINES {
        lines.push(format!("... (+{} more lines)", total - SAMPLE_MAX_LINES));
    }
    lines.join("\n")
}

/// Renders the friendly terminal report.
pub fn render_human(report: &AuditReport, show_sample: bool, use_color: bool) -> String {
    let p = ui::Palette::new(use_color);
    let (bold, dim, green, yellow, reset) = (p.bold, p.dim, p.green, p.yellow, p.reset);

    let repo_name = report
        .dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| report.dir.display().to_string());

    let detected = if report.detected.is_empty() {
        "general".to_string()
    } else {
        report.detected.join(", ")
    };

    let mut out = String::new();
    out.push_str(&format!(
        "{bold}tkr audit{reset} · {bold}{repo_name}{reset} ({dim}{detected} · {}{reset})\n",
        report.mode_label
    ));
    if report.may_write_cache_tools.is_empty() {
        out.push_str(&format!(
            "{dim}Checked in {:.1}s. No files were written and your stats history was not changed.{reset}\n\n",
            report.elapsed_ms as f64 / 1000.0
        ));
    } else {
        out.push_str(&format!(
            "{dim}Checked in {:.1}s. Stats history was not changed. Note: {} may write local build/cache folders.{reset}\n\n",
            report.elapsed_ms as f64 / 1000.0,
            report.may_write_cache_tools.join(", ")
        ));
    }

    if report.entries.is_empty() {
        out.push_str("No commands produced output to measure.\n");
    } else {
        let label_w = report
            .entries
            .iter()
            .map(|e| e.label.len())
            .max()
            .unwrap_or(10)
            .clamp(10, 32);

        out.push_str(&format!(
            "  {dim}{:<label_w$}  {:>9}  {:>9}  {:>8}  {:>10}  {}{reset}\n",
            "Command", "Original", "With tkr", "Smaller", "Tokens", "What changed"
        ));
        out.push_str(&format!(
            "  {dim}{}  {}  {}  {}  {}  {}{reset}\n",
            "─".repeat(label_w),
            "─────────",
            "─────────",
            "────────",
            "──────────",
            "────────────────────"
        ));

        let mut total_raw: u64 = 0;
        let mut total_tkr: u64 = 0;
        for entry in &report.entries {
            total_raw += entry.raw_bytes as u64;
            total_tkr += entry.compacted_bytes as u64;
            let saved = entry.raw_bytes.saturating_sub(entry.compacted_bytes) as u64;
            let pct = (saved * 100)
                .checked_div(entry.raw_bytes as u64)
                .unwrap_or(0);
            let est_tok = saved / 4;
            let pct_color = if pct >= 40 {
                green
            } else if pct >= 10 {
                yellow
            } else {
                dim
            };
            out.push_str(&format!(
                "  {:<label_w$}  {:>9}  {:>9}  {pct_color}{:>7}%{reset}  {:>10}  {dim}{}{reset}\n",
                entry.label,
                stats::fmt_bytes(entry.raw_bytes as u64),
                stats::fmt_bytes(entry.compacted_bytes as u64),
                pct,
                format!("-{}", stats::fmt_tokens(est_tok)),
                entry.kept_note,
            ));
        }

        let total_saved = total_raw.saturating_sub(total_tkr);
        let total_pct = (total_saved * 100).checked_div(total_raw).unwrap_or(0);
        let total_tok = total_saved / 4;
        let usd_per_100 = (total_tok as f64 * 100.0 / 1_000_000.0) * report.rate.per_m_tokens;

        out.push_str(&format!(
            "  {dim}{}  {}  {}  {}  {}{reset}\n",
            "─".repeat(label_w),
            "─────────",
            "─────────",
            "────────",
            "──────────"
        ));
        out.push_str(&format!(
            "  {bold}{:<label_w$}  {:>9}  {:>9}  {green}{:>7}%{reset}{bold}  {:>10}{reset}\n\n",
            "Total",
            stats::fmt_bytes(total_raw),
            stats::fmt_bytes(total_tkr),
            total_pct,
            format!("-{}", stats::fmt_tokens(total_tok)),
        ));

        out.push_str(&format!(
            "  Less text to read: {bold}~{} fewer tokens{reset} each time ({dim}estimated as saved bytes / 4{reset})\n",
            stats::fmt_tokens(total_tok)
        ));
        out.push_str(&format!(
            "  Rough cost saved:  {bold}~${usd_per_100:.2}{reset} per 100 runs ({dim}{}{reset})\n",
            stats::fmt_rate(&report.rate)
        ));
        out.push_str(
            "  Safety net:        errors, code matches, and exit codes stay intact. Full output is saved locally if trimmed.\n",
        );

        if show_sample
            && let Some(best) = report
                .entries
                .iter()
                .max_by_key(|e| e.raw_bytes.saturating_sub(e.compacted_bytes))
        {
            let saved = best.raw_bytes.saturating_sub(best.compacted_bytes);
            if saved > 0 {
                out.push_str(&format!(
                    "\n{bold}Sample: {}{reset} ({} -> {})\n",
                    best.label,
                    stats::fmt_bytes(best.raw_bytes as u64),
                    stats::fmt_bytes(best.compacted_bytes as u64),
                ));
                out.push_str(&format!("{dim}--- raw ---{reset}\n{}\n", best.raw_sample));
                out.push_str(&format!(
                    "{green}--- tkr ---{reset}\n{}\n",
                    best.compacted_sample
                ));
            }
        }
    }

    if !report.skipped.is_empty() {
        out.push_str(&format!("\n{bold}Skipped{reset}\n"));
        for item in &report.skipped {
            out.push_str(&format!(
                "  {dim}-{reset} {}: {dim}{}{reset}\n",
                item.label, item.reason
            ));
        }
    }

    if !report.also_available.is_empty() {
        out.push_str(&format!(
            "\n{bold}Also detected in this repo{reset}\n  {dim}{}{reset}\n",
            report.also_available.join(", ")
        ));
    }

    out.push('\n');
    let has_checks = report.skipped.iter().any(|s| s.reason.contains("--checks"));
    let has_tests = report
        .skipped
        .iter()
        .any(|s| s.reason.contains("--with-tests"));
    let has_online = report.skipped.iter().any(|s| s.reason.contains("--online"));
    let mut hints = Vec::new();
    if !report.checks && has_checks {
        hints.push("--checks");
    }
    if !report.with_tests && has_tests {
        hints.push("--with-tests");
    }
    if !report.online && has_online {
        hints.push("--online");
    }
    if !hints.is_empty() {
        out.push_str(&format!(
            "Tip: run {bold}tkr audit {}{reset} to include more tools, or {bold}tkr audit -- <cmd>{reset} to test any single command.\n",
            hints.join(" ")
        ));
    }
    if !show_sample && !report.entries.is_empty() {
        out.push_str(&format!(
            "Tip: add {bold}--sample{reset} to see a before/after example, or {bold}--share --out audit.md{reset} to save a Markdown report.\n"
        ));
    }
    out.push_str(&format!(
        "Ready to use it? Run {bold}tkr init --hook{reset} to connect your AI agent automatically.\n"
    ));

    out
}

/// Renders a copy-pasteable Markdown summary table (`--share`).
pub fn render_share_markdown(report: &AuditReport) -> String {
    let repo_name = report
        .dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| report.dir.display().to_string());

    let mut out = format!(
        "### `tkr audit`: `{repo_name}`\n\nHow much smaller common commands get with `tkr` ({}):\n\n| Command | Original | With `tkr` | Smaller by | Est. tokens saved |\n| :--- | ---: | ---: | ---: | ---: |\n",
        report.mode_label
    );

    let mut total_raw: u64 = 0;
    let mut total_tkr: u64 = 0;
    for entry in &report.entries {
        total_raw += entry.raw_bytes as u64;
        total_tkr += entry.compacted_bytes as u64;
        let saved = entry.raw_bytes.saturating_sub(entry.compacted_bytes) as u64;
        let pct = (saved * 100)
            .checked_div(entry.raw_bytes as u64)
            .unwrap_or(0);
        out.push_str(&format!(
            "| `{}` | {} | {} | {}% | -{} |\n",
            entry.label,
            stats::fmt_bytes(entry.raw_bytes as u64),
            stats::fmt_bytes(entry.compacted_bytes as u64),
            pct,
            stats::fmt_tokens(saved / 4),
        ));
    }
    let total_saved = total_raw.saturating_sub(total_tkr);
    let total_pct = (total_saved * 100).checked_div(total_raw).unwrap_or(0);
    out.push_str(&format!(
        "| **Total** | **{}** | **{}** | **{}%** | **-{}** |\n\n",
        stats::fmt_bytes(total_raw),
        stats::fmt_bytes(total_tkr),
        total_pct,
        stats::fmt_tokens(total_saved / 4),
    ));
    out.push_str(&format!(
        "*Checked in {:.1}s with `tkr {}`. Tokens are estimated as saved bytes / 4.*\n",
        report.elapsed_ms as f64 / 1000.0,
        env!("CARGO_PKG_VERSION"),
    ));
    out
}

/// Renders a machine-readable JSON report.
pub fn render_json(report: &AuditReport, include_sample: bool) -> String {
    let total_raw: u64 = report.entries.iter().map(|e| e.raw_bytes as u64).sum();
    let total_tkr: u64 = report
        .entries
        .iter()
        .map(|e| e.compacted_bytes as u64)
        .sum();
    let total_saved = total_raw.saturating_sub(total_tkr);
    let total_pct = (total_saved * 100).checked_div(total_raw).unwrap_or(0);
    let est_tokens = total_saved / 4;
    let usd_per_100 = (est_tokens as f64 * 100.0 / 1_000_000.0) * report.rate.per_m_tokens;

    let commands: Vec<serde_json::Value> = report
        .entries
        .iter()
        .map(|e| {
            let saved = e.raw_bytes.saturating_sub(e.compacted_bytes) as u64;
            let pct = (saved * 100).checked_div(e.raw_bytes as u64).unwrap_or(0);
            json!({
                "command": e.label,
                "tool": e.tool,
                "raw_bytes": e.raw_bytes,
                "tkr_bytes": e.compacted_bytes,
                "saved_bytes": saved,
                "saved_pct": pct,
                "est_tokens_saved": saved / 4,
                "kept": e.kept_note,
                "exit_code": e.exit_code,
                "duration_ms": e.duration_ms,
            })
        })
        .collect();

    let skipped: Vec<serde_json::Value> = report
        .skipped
        .iter()
        .map(|s| json!({ "command": s.label, "reason": s.reason }))
        .collect();

    let sample = if include_sample {
        report
            .entries
            .iter()
            .max_by_key(|e| e.raw_bytes.saturating_sub(e.compacted_bytes))
            .map(|best| {
                json!({
                    "command": best.label,
                    "raw": best.raw_sample,
                    "tkr": best.compacted_sample,
                })
            })
    } else {
        None
    };

    let payload = json!({
        "dir": report.dir.display().to_string(),
        "mode": report.mode_label,
        "detected": report.detected,
        "checks": report.checks,
        "with_tests": report.with_tests,
        "online": report.online,
        "may_write_cache_tools": report.may_write_cache_tools,
        "elapsed_ms": report.elapsed_ms,
        "rate_per_m_tokens": report.rate.per_m_tokens,
        "rate_label": report.rate.label,
        "totals": {
            "raw_bytes": total_raw,
            "tkr_bytes": total_tkr,
            "saved_bytes": total_saved,
            "saved_pct": total_pct,
            "est_tokens_saved": est_tokens,
            "est_usd_per_100_passes": (usd_per_100 * 1000.0).round() / 1000.0,
        },
        "commands": commands,
        "skipped": skipped,
        "also_available": report.also_available,
        "sample": sample,
    });

    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}
