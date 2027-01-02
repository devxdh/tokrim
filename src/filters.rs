//! MIT-licensed declarative TOML filter engine (`src/filters.rs`).
//!
//! Pure data transforms only — zero shell execution, linear-time `regex` (immune to ReDoS).
//!
//! Three-tier loading order:
//! 1. Embedded built-in filters (`filters/builtins.toml`, compiled via `include_str!`).
//! 2. User-global filters (`~/.config/tokrim/filters.toml`).
//! 3. Trust-gated project filters (`.tokrim/filters.toml`, ignored until `tkr trust` is run).

use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::Deserialize;

use crate::init;
use crate::transformer::logs::strip_ansi;

const BUILTINS_TOML: &str = include_str!("../filters/builtins.toml");

/// Raw TOML file envelope.
#[derive(Debug, Deserialize)]
pub struct FilterFile {
    #[serde(default)]
    pub filters: Vec<FilterDef>,
}

/// Declarative filter specification loaded from TOML.
#[derive(Debug, Clone, Deserialize)]
pub struct FilterDef {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub match_command: String,
    #[serde(default)]
    pub bypass_flags: Vec<String>,
    #[serde(default)]
    pub strip_ansi: bool,
    #[serde(default)]
    pub strip_lines_matching: Vec<String>,
    #[serde(default)]
    pub keep_lines_matching: Vec<String>,
    #[serde(default)]
    pub short_circuit_on_match: Vec<ShortCircuitRule>,
    #[serde(default)]
    pub group_repeated: bool,
    pub max_lines: Option<usize>,
    #[serde(default)]
    pub tests: Vec<FilterTest>,
}

/// Replaces the entire output with `message` when `pattern` matches.
#[derive(Debug, Clone, Deserialize)]
pub struct ShortCircuitRule {
    pub pattern: String,
    pub message: String,
}

/// Inline regression test inside a declarative filter TOML block.
#[derive(Debug, Clone, Deserialize)]
pub struct FilterTest {
    pub name: String,
    pub input: String,
    pub expected: Option<String>,
    pub expected_contains: Option<String>,
}

/// Compiled, ready-to-run filter with precompiled linear-time regexes.
#[derive(Clone)]
pub struct CompiledFilter {
    pub def: FilterDef,
    match_re: Regex,
    strip_res: Vec<Regex>,
    keep_res: Vec<Regex>,
    short_circuits: Vec<(Regex, String)>,
}

impl CompiledFilter {
    /// Compiles a [`FilterDef`], returning a descriptive error on invalid regex syntax.
    pub fn compile(def: FilterDef) -> Result<Self, String> {
        let match_re = Regex::new(&def.match_command)
            .map_err(|e| format!("filter '{}': invalid match_command: {e}", def.name))?;
        let mut strip_res = Vec::with_capacity(def.strip_lines_matching.len());
        for pat in &def.strip_lines_matching {
            strip_res.push(
                Regex::new(pat).map_err(|e| {
                    format!("filter '{}': invalid strip regex '{pat}': {e}", def.name)
                })?,
            );
        }
        let mut keep_res = Vec::with_capacity(def.keep_lines_matching.len());
        for pat in &def.keep_lines_matching {
            keep_res.push(
                Regex::new(pat).map_err(|e| {
                    format!("filter '{}': invalid keep regex '{pat}': {e}", def.name)
                })?,
            );
        }
        let mut short_circuits = Vec::with_capacity(def.short_circuit_on_match.len());
        for sc in &def.short_circuit_on_match {
            let re = Regex::new(&sc.pattern).map_err(|e| {
                format!(
                    "filter '{}': invalid short_circuit regex '{}': {e}",
                    def.name, sc.pattern
                )
            })?;
            short_circuits.push((re, sc.message.clone()));
        }
        Ok(Self {
            def,
            match_re,
            strip_res,
            keep_res,
            short_circuits,
        })
    }

    /// Returns true if this filter matches `command_line`.
    pub fn matches(&self, command_line: &str) -> bool {
        self.match_re.is_match(command_line)
    }

    /// Returns true if any arg matches a configured `bypass_flags` entry (exact or `--flag=...`).
    pub fn should_bypass_args(&self, args: &[String]) -> bool {
        if self.def.bypass_flags.is_empty() {
            return false;
        }
        args.iter().any(|arg| {
            self.def
                .bypass_flags
                .iter()
                .any(|bf| arg == bf || (bf.starts_with("--") && arg.starts_with(&format!("{bf}="))))
        })
    }

    /// Applies the filter's declarative rules to `input` (assuming success exit code).
    pub fn apply(&self, input: &str) -> String {
        self.apply_with_exit(input, true)
    }

    /// Applies the filter's declarative rules to `input`, gating `short_circuit_on_match`
    /// on `exit_ok` so non-zero failures are never masked as a clean success summary.
    pub fn apply_with_exit(&self, input: &str, exit_ok: bool) -> String {
        let normalized = if self.def.strip_ansi {
            strip_ansi(input)
        } else {
            std::borrow::Cow::Borrowed(input)
        };

        if exit_ok {
            for (re, msg) in &self.short_circuits {
                if re.is_match(&normalized) {
                    return msg.clone();
                }
            }
        }

        let mut lines: Vec<String> = Vec::new();
        for line in normalized.lines() {
            if !self.keep_res.is_empty() && !self.keep_res.iter().any(|re| re.is_match(line)) {
                continue;
            }
            if self.strip_res.iter().any(|re| re.is_match(line)) {
                continue;
            }
            lines.push(line.to_string());
        }

        if self.def.group_repeated {
            let mut grouped: Vec<String> = Vec::with_capacity(lines.len());
            let mut i = 0;
            while i < lines.len() {
                let mut count = 1usize;
                while i + count < lines.len() && lines[i + count] == lines[i] {
                    count += 1;
                }
                if count > 1 {
                    grouped.push(format!("{} (x{count})", lines[i]));
                } else {
                    grouped.push(lines[i].clone());
                }
                i += count;
            }
            lines = grouped;
        }

        if let Some(max) = self.def.max_lines
            && lines.len() > max
        {
            // Keep head and tail so failure summaries at the bottom survive capping.
            let omitted = lines.len() - max;
            let head = max / 2;
            let tail = max - head;
            let mut capped = Vec::with_capacity(max + 1);
            capped.extend(lines[..head].iter().cloned());
            capped.push(format!("... ({omitted} more lines omitted)"));
            capped.extend(lines[lines.len() - tail..].iter().cloned());
            lines = capped;
        }

        lines.join("\n")
    }
}

/// Parses and compiles a TOML filter file.
pub fn parse_filters_toml(toml_str: &str) -> Result<Vec<CompiledFilter>, String> {
    let parsed: FilterFile =
        toml::from_str(toml_str).map_err(|e| format!("failed to parse filters TOML: {e}"))?;
    parsed
        .filters
        .into_iter()
        .map(CompiledFilter::compile)
        .collect()
}

/// Loads all embedded built-in MIT filters (cached once per process).
pub fn load_builtin_filters() -> Result<Vec<CompiledFilter>, String> {
    static CACHE: std::sync::OnceLock<Result<Vec<CompiledFilter>, String>> =
        std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| parse_filters_toml(BUILTINS_TOML))
        .clone()
}

/// Resolves the user-global filters file (`~/.config/tokrim/filters.toml`).
pub fn user_filters_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("tokrim").join("filters.toml"));
    }
    init::home_dir().map(|h| h.join(".config").join("tokrim").join("filters.toml"))
}

/// Resolves the trusted-repo allowlist file (`$XDG_STATE_HOME/tokrim/trusted_repos.txt`).
pub fn trusted_repos_path() -> PathBuf {
    if let Ok(state) = std::env::var("XDG_STATE_HOME")
        && !state.is_empty()
    {
        return PathBuf::from(state)
            .join("tokrim")
            .join("trusted_repos.txt");
    }
    if let Some(h) = init::home_dir() {
        return h
            .join(".local")
            .join("state")
            .join("tokrim")
            .join("trusted_repos.txt");
    }
    std::env::temp_dir().join("tokrim-trusted-repos.txt")
}

/// Returns true if `dir` is explicitly trusted for `.tokrim/filters.toml`.
pub fn is_repo_trusted(dir: &Path, trust_file: &Path) -> bool {
    let Ok(canonical) = fs::canonicalize(dir) else {
        return false;
    };
    let target = canonical.to_string_lossy();
    let Ok(content) = fs::read_to_string(trust_file) else {
        return false;
    };
    content.lines().any(|line| line.trim() == target)
}

/// Adds `dir` to `trust_file` idempotently.
pub fn trust_repo(dir: &Path, trust_file: &Path) -> Result<PathBuf, String> {
    let canonical =
        fs::canonicalize(dir).map_err(|e| format!("cannot resolve {}: {e}", dir.display()))?;
    if is_repo_trusted(&canonical, trust_file) {
        return Ok(canonical);
    }
    let mut existing = fs::read_to_string(trust_file).unwrap_or_default();
    if !existing.is_empty() && !existing.ends_with('\n') {
        existing.push('\n');
    }
    existing.push_str(&canonical.to_string_lossy());
    existing.push('\n');
    init::rules::write_file_atomic(trust_file, existing.as_bytes())
        .map_err(|e| format!("failed to write {}: {e}", trust_file.display()))?;
    Ok(canonical)
}

/// Removes `dir` from `trust_file` if present.
pub fn revoke_repo(dir: &Path, trust_file: &Path) -> Result<bool, String> {
    let Ok(canonical) = fs::canonicalize(dir) else {
        return Ok(false);
    };
    let target = canonical.to_string_lossy();
    let Ok(content) = fs::read_to_string(trust_file) else {
        return Ok(false);
    };
    let remaining: Vec<&str> = content
        .lines()
        .filter(|line| !line.trim().is_empty() && line.trim() != target)
        .collect();
    if remaining.len() == content.lines().filter(|l| !l.trim().is_empty()).count() {
        return Ok(false);
    }
    let mut out = remaining.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    init::rules::write_file_atomic(trust_file, out.as_bytes())
        .map_err(|e| format!("failed to write {}: {e}", trust_file.display()))?;
    Ok(true)
}

/// Loads active declarative filters (trusted project > user-global > embedded built-ins).
pub fn load_active_filters(cwd: Option<&Path>) -> Vec<CompiledFilter> {
    let mut all = Vec::new();
    if let Some(dir) = cwd {
        let mut candidate_dir = Some(dir.to_path_buf());
        if !dir.join(".tokrim").join("filters.toml").is_file()
            && let Some(root) = crate::undo::find_git_root(dir)
        {
            candidate_dir = Some(root);
        }
        if let Some(ref base) = candidate_dir {
            let proj = base.join(".tokrim").join("filters.toml");
            if proj.is_file()
                && is_repo_trusted(base, &trusted_repos_path())
                && let Ok(text) = fs::read_to_string(&proj)
                && let Ok(filters) = parse_filters_toml(&text)
            {
                all.extend(filters);
            }
        }
    }
    if let Some(user_path) = user_filters_path()
        && user_path.is_file()
        && let Ok(text) = fs::read_to_string(&user_path)
        && let Ok(filters) = parse_filters_toml(&text)
    {
        all.extend(filters);
    }
    if let Ok(builtins) = load_builtin_filters() {
        all.extend(builtins);
    }
    all
}

/// Runs all inline tests in `filters` and returns `(passed, failures)`.
pub fn run_inline_tests(filters: &[CompiledFilter]) -> (usize, Vec<String>) {
    let mut passed = 0usize;
    let mut failures = Vec::new();
    for filter in filters {
        for test in &filter.def.tests {
            let actual = filter.apply(&test.input);
            let ok_exact = test
                .expected
                .as_deref()
                .is_none_or(|exp| actual.trim() == exp.trim());
            let ok_contains = test
                .expected_contains
                .as_deref()
                .is_none_or(|sub| actual.contains(sub));
            if ok_exact && ok_contains {
                passed += 1;
            } else {
                failures.push(format!(
                    "{}::{}: got {:?}",
                    filter.def.name, test.name, actual
                ));
            }
        }
    }
    (passed, failures)
}

/// CLI entrypoint for `tkr filter <list|test>`.
pub fn run_filter_cmd(args: &[String]) -> i32 {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr filter <list|test>\n\n\
             Inspect and test built-in, user, and trusted project TOML filters."
        );
        return 0;
    }
    if args.len() > 1 {
        eprintln!("tkr filter: unexpected argument '{}'", args[1]);
        return 2;
    }
    let sub = args.first().map(String::as_str).unwrap_or("list");
    match sub {
        "list" => {
            let cwd = std::env::current_dir().ok();
            let filters = load_active_filters(cwd.as_deref());
            for f in filters {
                println!("{:<18} {}", f.def.name, f.def.description);
            }
            0
        }
        "test" => {
            let cwd = std::env::current_dir().ok();
            let filters = load_active_filters(cwd.as_deref());
            let (passed, failures) = run_inline_tests(&filters);
            if failures.is_empty() {
                println!(
                    "ok: {passed} filter test(s) passed ({} filters)",
                    filters.len()
                );
                0
            } else {
                for fail in &failures {
                    eprintln!("FAIL {fail}");
                }
                eprintln!("{} passed, {} failed", passed, failures.len());
                1
            }
        }
        other => {
            let subs = ["list", "test"];
            if let Some(sug) = crate::ui::did_you_mean(other, &subs) {
                eprintln!("tkr filter: unknown subcommand '{other}'. Did you mean '{sug}'?");
            } else {
                eprintln!("tkr filter: unknown subcommand '{other}' (expected list or test)");
            }
            2
        }
    }
}

/// CLI entrypoint for `tkr trust [--revoke|--list] [path]`.
pub fn run_trust_cmd(args: &[String]) -> i32 {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr trust [--revoke|--list] [path]\n\n\
             Trust or revoke a repo directory so its `.tokrim/filters.toml` is allowed to load."
        );
        return 0;
    }

    let mut list_only = false;
    let mut revoke = false;
    let mut explicit_target: Option<PathBuf> = None;
    for arg in args {
        match arg.as_str() {
            "--list" => list_only = true,
            "--revoke" => revoke = true,
            other if other.starts_with('-') => {
                let flags = ["--revoke", "--list", "--help"];
                if let Some(sug) = crate::ui::did_you_mean(other, &flags) {
                    eprintln!("tkr trust: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr trust: unknown option '{other}'");
                }
                return 2;
            }
            path if explicit_target.is_none() => explicit_target = Some(PathBuf::from(path)),
            extra => {
                eprintln!("tkr trust: unexpected argument '{extra}'");
                return 2;
            }
        }
    }

    if list_only && revoke {
        eprintln!("tkr trust: cannot combine --list and --revoke");
        return 2;
    }

    let trust_file = trusted_repos_path();
    if list_only {
        if explicit_target.is_some() {
            eprintln!("tkr trust: --list does not take a path argument");
            return 2;
        }
        let content = fs::read_to_string(&trust_file).unwrap_or_default();
        if content.trim().is_empty() {
            println!("No trusted repositories.");
        } else {
            print!("{content}");
        }
        return 0;
    }

    let target = explicit_target
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    if revoke {
        match revoke_repo(&target, &trust_file) {
            Ok(true) => println!("Revoked trust for {}", target.display()),
            Ok(false) => println!("Repository was not trusted: {}", target.display()),
            Err(e) => {
                eprintln!("tkr trust: {e}");
                return 1;
            }
        }
        return 0;
    }

    match trust_repo(&target, &trust_file) {
        Ok(canonical) => {
            println!("Trusted {} for .tokrim/filters.toml", canonical.display());
            0
        }
        Err(e) => {
            eprintln!("tkr trust: {e}");
            1
        }
    }
}
