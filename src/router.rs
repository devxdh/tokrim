//! Command allowlist and content-based pipeline routing for `tkr`.
//!
//! `tkr` uses an allowlist rather than a denylist: only known-noisy `gh` subcommands
//! and `curl`/`wget` HTML or JSON outputs enter a compaction pipeline. All other
//! commands pass straight through to the upstream binary.

use std::path::Path;

mod tools;
pub(crate) use tools::gh_positional_subcommands;
pub(crate) use tools::git_positional_subcommands;
pub(crate) use tools::glab_positional_subcommands;
use tools::{
    aws_should_bypass, az_should_bypass, biome_should_bypass, bun_should_bypass,
    bunx_should_bypass, cargo_should_bypass, cpp_build_should_bypass, curl_has_bypass_flag,
    docker_format_value, docker_positional_subcommands, esbuild_should_bypass,
    eslint_should_bypass, find_should_bypass, gcloud_should_bypass, go_should_bypass,
    golangci_lint_should_bypass, gradle_should_bypass, grep_should_bypass, is_docker_allowlisted,
    is_gh_allowlisted, is_git_allowlisted, is_glab_allowlisted, is_kubectl_allowlisted,
    jest_should_bypass, kubectl_output_format, kubectl_positional_subcommands, ls_should_bypass,
    mvn_should_bypass, mypy_should_bypass, next_should_bypass, node_should_bypass,
    npm_should_bypass, npx_should_bypass, oxfmt_should_bypass, oxlint_should_bypass,
    pip_should_bypass, playwright_should_bypass, pnpm_should_bypass, prettier_should_bypass,
    pytest_should_bypass, rg_should_bypass, ruff_should_bypass, terraform_should_bypass,
    tree_should_bypass, tsc_should_bypass, uv_should_bypass, vite_should_bypass,
    vitest_should_bypass, wget_should_bypass, yarn_should_bypass,
};

/// Canonical list of all primary tool binary names supported by `tkr` (49 tools).
pub const PRIMARY_BINARIES: &[&str] = &[
    "gh",
    "glab",
    "kubectl",
    "docker",
    "git",
    "pytest",
    "ruff",
    "mypy",
    "pip",
    "uv",
    "cargo",
    "go",
    "golangci-lint",
    "terraform",
    "tofu",
    "aws",
    "gcloud",
    "az",
    "mvn",
    "gradle",
    "ctest",
    "make",
    "ninja",
    "vitest",
    "jest",
    "playwright",
    "bun",
    "bunx",
    "node",
    "tsc",
    "eslint",
    "oxlint",
    "biome",
    "prettier",
    "oxfmt",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "vite",
    "esbuild",
    "next",
    "curl",
    "wget",
    "rg",
    "grep",
    "find",
    "ls",
    "tree",
];

/// Canonical list of all command names (including aliases `pip3`, `mvnw`, `gradlew`) owned by `tkr`.
pub const ALL_COMMAND_NAMES: &[&str] = &[
    "gh",
    "glab",
    "kubectl",
    "docker",
    "git",
    "pytest",
    "ruff",
    "mypy",
    "pip",
    "pip3",
    "uv",
    "cargo",
    "go",
    "golangci-lint",
    "terraform",
    "tofu",
    "aws",
    "gcloud",
    "az",
    "mvn",
    "mvnw",
    "gradle",
    "gradlew",
    "ctest",
    "make",
    "ninja",
    "vitest",
    "jest",
    "playwright",
    "bun",
    "bunx",
    "node",
    "tsc",
    "eslint",
    "oxlint",
    "biome",
    "prettier",
    "oxfmt",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "vite",
    "esbuild",
    "next",
    "curl",
    "wget",
    "rg",
    "grep",
    "find",
    "ls",
    "tree",
];

/// Upstream CLI tool recognized by `tkr`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetTool {
    Gh,
    Glab,
    Kubectl,
    Docker,
    Git,
    Pytest,
    Ruff,
    Mypy,
    Pip,
    Uv,
    Cargo,
    Go,
    GolangciLint,
    Terraform,
    Tofu,
    Aws,
    Gcloud,
    Az,
    Mvn,
    Gradle,
    Ctest,
    Make,
    Ninja,
    Vitest,
    Jest,
    Playwright,
    Bun,
    Bunx,
    Node,
    Tsc,
    Eslint,
    Oxlint,
    Biome,
    Prettier,
    Oxfmt,
    Npm,
    Npx,
    Pnpm,
    Yarn,
    Vite,
    Esbuild,
    Next,
    Curl,
    Wget,
    Rg,
    Grep,
    Find,
    Ls,
    Tree,
    Unknown,
}

impl TargetTool {
    /// Returns the canonical lowercase binary name for this tool.
    pub fn as_str(&self) -> &'static str {
        match self {
            TargetTool::Gh => "gh",
            TargetTool::Glab => "glab",
            TargetTool::Kubectl => "kubectl",
            TargetTool::Docker => "docker",
            TargetTool::Git => "git",
            TargetTool::Pytest => "pytest",
            TargetTool::Ruff => "ruff",
            TargetTool::Mypy => "mypy",
            TargetTool::Pip => "pip",
            TargetTool::Uv => "uv",
            TargetTool::Cargo => "cargo",
            TargetTool::Go => "go",
            TargetTool::GolangciLint => "golangci-lint",
            TargetTool::Terraform => "terraform",
            TargetTool::Tofu => "tofu",
            TargetTool::Aws => "aws",
            TargetTool::Gcloud => "gcloud",
            TargetTool::Az => "az",
            TargetTool::Mvn => "mvn",
            TargetTool::Gradle => "gradle",
            TargetTool::Ctest => "ctest",
            TargetTool::Make => "make",
            TargetTool::Ninja => "ninja",
            TargetTool::Vitest => "vitest",
            TargetTool::Jest => "jest",
            TargetTool::Playwright => "playwright",
            TargetTool::Bun => "bun",
            TargetTool::Bunx => "bunx",
            TargetTool::Node => "node",
            TargetTool::Tsc => "tsc",
            TargetTool::Eslint => "eslint",
            TargetTool::Oxlint => "oxlint",
            TargetTool::Biome => "biome",
            TargetTool::Prettier => "prettier",
            TargetTool::Oxfmt => "oxfmt",
            TargetTool::Npm => "npm",
            TargetTool::Npx => "npx",
            TargetTool::Pnpm => "pnpm",
            TargetTool::Yarn => "yarn",
            TargetTool::Vite => "vite",
            TargetTool::Esbuild => "esbuild",
            TargetTool::Next => "next",
            TargetTool::Curl => "curl",
            TargetTool::Wget => "wget",
            TargetTool::Rg => "rg",
            TargetTool::Grep => "grep",
            TargetTool::Find => "find",
            TargetTool::Ls => "ls",
            TargetTool::Tree => "tree",
            TargetTool::Unknown => "unknown",
        }
    }

    pub(crate) fn from_name(name: &str) -> Self {
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let lower = base.to_ascii_lowercase();
        let trimmed = lower
            .strip_suffix(".exe")
            .or_else(|| lower.strip_suffix(".cmd"))
            .or_else(|| lower.strip_suffix(".bat"))
            .unwrap_or(&lower);
        match trimmed {
            "gh" => TargetTool::Gh,
            "glab" => TargetTool::Glab,
            "kubectl" => TargetTool::Kubectl,
            "docker" => TargetTool::Docker,
            "git" => TargetTool::Git,
            "pytest" => TargetTool::Pytest,
            "ruff" => TargetTool::Ruff,
            "mypy" => TargetTool::Mypy,
            "pip" | "pip3" => TargetTool::Pip,
            "uv" => TargetTool::Uv,
            "cargo" => TargetTool::Cargo,
            "go" => TargetTool::Go,
            "golangci-lint" => TargetTool::GolangciLint,
            "terraform" => TargetTool::Terraform,
            "tofu" => TargetTool::Tofu,
            "aws" => TargetTool::Aws,
            "gcloud" => TargetTool::Gcloud,
            "az" => TargetTool::Az,
            "mvn" | "mvnw" => TargetTool::Mvn,
            "gradle" | "gradlew" => TargetTool::Gradle,
            "ctest" => TargetTool::Ctest,
            "make" => TargetTool::Make,
            "ninja" => TargetTool::Ninja,
            "vitest" => TargetTool::Vitest,
            "jest" => TargetTool::Jest,
            "playwright" => TargetTool::Playwright,
            "bun" => TargetTool::Bun,
            "bunx" => TargetTool::Bunx,
            "node" => TargetTool::Node,
            "tsc" => TargetTool::Tsc,
            "eslint" => TargetTool::Eslint,
            "oxlint" => TargetTool::Oxlint,
            "biome" => TargetTool::Biome,
            "prettier" => TargetTool::Prettier,
            "oxfmt" => TargetTool::Oxfmt,
            "npm" => TargetTool::Npm,
            "npx" => TargetTool::Npx,
            "pnpm" => TargetTool::Pnpm,
            "yarn" => TargetTool::Yarn,
            "vite" => TargetTool::Vite,
            "esbuild" => TargetTool::Esbuild,
            "next" => TargetTool::Next,
            "curl" => TargetTool::Curl,
            "wget" => TargetTool::Wget,
            "rg" => TargetTool::Rg,
            "grep" => TargetTool::Grep,
            "find" => TargetTool::Find,
            "ls" => TargetTool::Ls,
            "tree" => TargetTool::Tree,
            _ => TargetTool::Unknown,
        }
    }
}

/// Selects JSON cleanup rules based on the upstream source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonProfile {
    /// Strips GitHub REST/GraphQL boilerplate (`*_url`, `node_id`, etc.) and cleans `"body"` Markdown.
    GitHub,
    /// Strips GitLab REST/GraphQL boilerplate (`avatar_url`, `gravatar_id`, `_links`, empty `time_stats`)
    /// and cleans `"description"` and `"body"` Markdown.
    GitLab,
    /// Strips Kubernetes `managedFields`, `last-applied-configuration` annotation, and empty fields.
    Kubernetes,
    /// Strips Docker `GraphDriver` overlay paths, zero resource limits, and default-false flags.
    Docker,
    /// Prunes empty values and collapses repeated spaces in strings.
    Generic,
}

/// Compaction pipeline chosen for a command or `tkr pipe` input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pipeline {
    Markdown,
    Logs,
    Describe,
    Diff,
    Git,
    Pytest,
    PyTool,
    Cargo,
    Go,
    Infra,
    Build,
    JsTest,
    JsDiag,
    JsPkg,
    List,
    Search,
    Fs,
    Json(JsonProfile),
    Html,
    Passthrough,
}

/// Parses a symlink/shim invocation by inspecting only `argv[0]` (e.g. `git init`).
/// Returns `None` when invoked explicitly as `tkr`.
pub fn parse_shim_invocation(argv: &[String]) -> Option<(TargetTool, Vec<String>)> {
    let first = argv.first()?;
    let raw_name = Path::new(first)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(first.as_str());
    let bin_name = raw_name.strip_suffix(".exe").unwrap_or(raw_name);
    let tool = TargetTool::from_name(bin_name);
    if tool == TargetTool::Unknown {
        None
    } else {
        Some((tool, argv[1..].to_vec()))
    }
}

/// Parses either shim invocation (`gh pr view 1`) or explicit invocation (`tkr gh pr view 1`).
pub fn parse_invocation(argv: &[String]) -> Option<(TargetTool, Vec<String>)> {
    if let Some(shim) = parse_shim_invocation(argv) {
        return Some(shim);
    }
    let second = argv.get(1)?;
    let tool = TargetTool::from_name(second.as_str());
    if tool == TargetTool::Unknown {
        None
    } else {
        Some((tool, argv[2..].to_vec()))
    }
}

/// Recognized `python -m <module>` invocation (kept out of `PRIMARY_BINARIES` so `tkr`
/// never claims generic `python`/`python3` scripts in completions or `rtk` coexistence).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PythonModule {
    pub module: &'static str,
    pub pipeline: Pipeline,
    pub dual_stream: bool,
}

/// Returns `true` when `name` refers to a `python` or `python3` executable.
pub fn is_python_binary(name: &str) -> bool {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let lower = base.to_ascii_lowercase();
    let trimmed = lower
        .strip_suffix(".exe")
        .or_else(|| lower.strip_suffix(".cmd"))
        .or_else(|| lower.strip_suffix(".bat"))
        .unwrap_or(&lower);
    matches!(trimmed, "python" | "python3")
}

/// Matches `python`/`python3 [-u|-B] -m <pytest|mypy|ruff|unittest> [args...]` and returns
/// the routed module metadata plus the trailing module arguments.
pub fn python_module_invocation<'a>(
    tool_name: &str,
    args: &'a [String],
) -> Option<(PythonModule, &'a [String])> {
    if !is_python_binary(tool_name) {
        return None;
    }
    let mut idx = 0usize;
    while let Some(arg) = args.get(idx) {
        if matches!(arg.as_str(), "-u" | "-B") {
            idx += 1;
        } else {
            break;
        }
    }
    if args.get(idx).map(String::as_str) != Some("-m") {
        return None;
    }
    let module = args.get(idx + 1).map(String::as_str)?;
    let mod_args = &args[idx + 2..];
    let info = match module {
        "pytest" => PythonModule {
            module: "pytest",
            pipeline: Pipeline::Pytest,
            dual_stream: true,
        },
        "mypy" => PythonModule {
            module: "mypy",
            pipeline: Pipeline::PyTool,
            dual_stream: true,
        },
        "ruff" => PythonModule {
            module: "ruff",
            pipeline: Pipeline::PyTool,
            dual_stream: true,
        },
        "unittest" => PythonModule {
            module: "unittest",
            pipeline: Pipeline::PyTool,
            dual_stream: true,
        },
        _ => return None,
    };
    Some((info, mod_args))
}

/// Returns `true` when a `python -m <module>` invocation should pass through untouched.
pub fn python_module_should_bypass(module: &str, mod_args: &[String]) -> bool {
    if std::env::var_os("TOKRIM_BYPASS").is_some_and(|v| v == "1") {
        return true;
    }
    match module {
        "pytest" => pytest_should_bypass(mod_args),
        "mypy" => mypy_should_bypass(mod_args),
        "ruff" => ruff_should_bypass(mod_args),
        "unittest" => mod_args
            .iter()
            .any(|a| matches!(a.as_str(), "-h" | "--help")),
        _ => true,
    }
}

/// Returns true when `tkr` should bypass compaction and pass through directly.
/// Uses an allowlist for `gh` subcommands so auth/git/interactive commands are never touched.
pub fn should_bypass(tool: TargetTool, args: &[String]) -> bool {
    if std::env::var_os("TOKRIM_BYPASS").is_some_and(|v| v == "1") {
        return true;
    }

    match tool {
        TargetTool::Gh => {
            for arg in args {
                if matches!(
                    arg.as_str(),
                    "--jq"
                        | "-q"
                        | "--template"
                        | "-t"
                        | "--web"
                        | "-w"
                        | "--help"
                        | "-h"
                        | "--version"
                ) || arg.starts_with("--jq=")
                    || arg.starts_with("--template=")
                {
                    return true;
                }
            }
            !is_gh_allowlisted(args)
        }
        TargetTool::Glab => {
            for arg in args {
                if matches!(
                    arg.as_str(),
                    "--web" | "-w" | "--help" | "-h" | "--version" | "-v"
                ) {
                    return true;
                }
            }
            !is_glab_allowlisted(args)
        }
        TargetTool::Kubectl => {
            for (idx, arg) in args.iter().enumerate() {
                if matches!(
                    arg.as_str(),
                    "-f" | "--follow"
                        | "-w"
                        | "--watch"
                        | "--watch-only"
                        | "-i"
                        | "--stdin"
                        | "-t"
                        | "--tty"
                        | "--help"
                        | "-h"
                        | "--version"
                ) || arg.starts_with("--template=")
                    || arg == "--template"
                    || arg.starts_with("--raw=")
                    || arg == "--raw"
                {
                    return true;
                }
                if let Some(fmt) = kubectl_output_format(args, idx, arg)
                    && (fmt == "yaml"
                        || fmt == "name"
                        || fmt.starts_with("jsonpath")
                        || fmt.starts_with("go-template")
                        || fmt.starts_with("custom-columns"))
                {
                    return true;
                }
                if arg.starts_with('-')
                    && !arg.starts_with("--")
                    && arg.len() > 1
                    && arg[1..].chars().any(|c| matches!(c, 'f' | 'w' | 'i' | 't'))
                {
                    // Guard against `-o` / `-n` / `-l` etc. whose attached value might contain f/w/i/t.
                    let first_short = arg.as_bytes()[1];
                    if !matches!(first_short, b'o' | b'n' | b'l' | b'c' | b's' | b'v') {
                        return true;
                    }
                }
            }
            !is_kubectl_allowlisted(args)
        }
        TargetTool::Docker => {
            let (cmd, sub) = docker_positional_subcommands(args);
            let is_logs = cmd == "logs" || sub == "logs";
            let is_inspect = cmd == "inspect" || sub == "inspect";
            let mut saw_sub = false;
            for (idx, arg) in args.iter().enumerate() {
                if arg == "logs" || arg == "inspect" {
                    saw_sub = true;
                }
                if matches!(
                    arg.as_str(),
                    "--follow"
                        | "-w"
                        | "--watch"
                        | "-i"
                        | "--interactive"
                        | "-t"
                        | "--tty"
                        | "--help"
                        | "-h"
                        | "--version"
                        | "-v"
                ) {
                    return true;
                }
                // `docker compose -f file.yml logs` uses `-f` as `--file` before `logs`,
                // whereas `docker logs -ft <id>` uses `-f` as `--follow` after `logs`.
                if is_logs
                    && saw_sub
                    && (arg == "-f"
                        || (arg.starts_with('-')
                            && !arg.starts_with("--")
                            && arg.len() > 1
                            && arg[1..].contains('f')))
                {
                    return true;
                }
                // `docker inspect -f '{{.State.Running}}'` is Go template format.
                if is_inspect && (arg == "-f" || arg.starts_with("-f=")) {
                    let val = if arg == "-f" {
                        args.get(idx + 1).map(String::as_str)
                    } else {
                        arg.strip_prefix("-f=")
                    };
                    if let Some(fmt) = val
                        && fmt != "json"
                        && !fmt.starts_with("table")
                    {
                        return true;
                    }
                }
            }
            if let Some(fmt) = docker_format_value(args)
                && fmt != "json"
                && !fmt.starts_with("table")
            {
                return true;
            }
            !is_docker_allowlisted(args)
        }
        TargetTool::Git => {
            let is_status = git_positional_subcommands(args).0 == "status";
            let has_patch = args.iter().any(|a| a == "-p" || a == "--patch");
            let mut after_double_dash = false;
            for arg in args {
                if arg == "--" {
                    after_double_dash = true;
                    continue;
                }
                if after_double_dash {
                    continue;
                }
                if matches!(
                    arg.as_str(),
                    "--help"
                        | "-h"
                        | "--version"
                        | "--porcelain"
                        | "--short"
                        | "-s"
                        | "--oneline"
                        | "--name-only"
                        | "--name-status"
                        | "--numstat"
                        | "--shortstat"
                        | "--raw"
                        | "--show-current"
                        | "--output"
                        | "-z"
                ) || (!has_patch && (arg == "--stat" || arg.starts_with("--stat=")))
                    || arg.starts_with("--porcelain=")
                    || arg.starts_with("--output=")
                    || arg.starts_with("--format=")
                    || arg.starts_with("--pretty=")
                    || arg == "--format"
                    || arg == "--pretty"
                    || (is_status
                        && arg.starts_with('-')
                        && !arg.starts_with("--")
                        && arg[1..].contains('s'))
                {
                    return true;
                }
            }
            !is_git_allowlisted(args)
        }
        TargetTool::Pytest => pytest_should_bypass(args),
        TargetTool::Ruff => ruff_should_bypass(args),
        TargetTool::Mypy => mypy_should_bypass(args),
        TargetTool::Pip => pip_should_bypass(args),
        TargetTool::Uv => uv_should_bypass(args),
        TargetTool::Cargo => cargo_should_bypass(args),
        TargetTool::Go => go_should_bypass(args),
        TargetTool::GolangciLint => golangci_lint_should_bypass(args),
        TargetTool::Terraform | TargetTool::Tofu => terraform_should_bypass(args),
        TargetTool::Aws => aws_should_bypass(args),
        TargetTool::Gcloud => gcloud_should_bypass(args),
        TargetTool::Az => az_should_bypass(args),
        TargetTool::Mvn => mvn_should_bypass(args),
        TargetTool::Gradle => gradle_should_bypass(args),
        TargetTool::Ctest | TargetTool::Make | TargetTool::Ninja => {
            cpp_build_should_bypass(tool.as_str(), args)
        }
        TargetTool::Vitest => vitest_should_bypass(args),
        TargetTool::Jest => jest_should_bypass(args),
        TargetTool::Playwright => playwright_should_bypass(args),
        TargetTool::Bun => bun_should_bypass(args),
        TargetTool::Bunx => bunx_should_bypass(args),
        TargetTool::Node => node_should_bypass(args),
        TargetTool::Tsc => tsc_should_bypass(args),
        TargetTool::Eslint => eslint_should_bypass(args),
        TargetTool::Oxlint => oxlint_should_bypass(args),
        TargetTool::Biome => biome_should_bypass(args),
        TargetTool::Prettier => prettier_should_bypass(args),
        TargetTool::Oxfmt => oxfmt_should_bypass(args),
        TargetTool::Npm => npm_should_bypass(args),
        TargetTool::Npx => npx_should_bypass(args),
        TargetTool::Pnpm => pnpm_should_bypass(args),
        TargetTool::Yarn => yarn_should_bypass(args),
        TargetTool::Vite => vite_should_bypass(args),
        TargetTool::Esbuild => esbuild_should_bypass(args),
        TargetTool::Next => next_should_bypass(args),
        TargetTool::Curl => curl_has_bypass_flag(args),
        TargetTool::Wget => wget_should_bypass(args),
        TargetTool::Rg => rg_should_bypass(args),
        TargetTool::Grep => grep_should_bypass(args),
        TargetTool::Find => find_should_bypass(args),
        TargetTool::Ls => ls_should_bypass(args),
        TargetTool::Tree => tree_should_bypass(args),
        TargetTool::Unknown => true,
    }
}

/// Returns the dual-stream compaction pipeline when a tool emits structured diagnostics
/// on both `stdout` and `stderr` (single source of truth shared by CLI and MCP).
pub fn dual_stream_pipeline(tool: TargetTool, args: &[String]) -> Option<Pipeline> {
    match tool {
        TargetTool::Cargo => Some(Pipeline::Cargo),
        TargetTool::Go => Some(Pipeline::Go),
        TargetTool::GolangciLint | TargetTool::Terraform | TargetTool::Tofu => {
            Some(Pipeline::Infra)
        }
        TargetTool::Mvn
        | TargetTool::Gradle
        | TargetTool::Ctest
        | TargetTool::Make
        | TargetTool::Ninja => Some(Pipeline::Build),
        TargetTool::Ruff | TargetTool::Mypy | TargetTool::Pip | TargetTool::Uv => {
            Some(Pipeline::PyTool)
        }
        TargetTool::Vitest | TargetTool::Jest | TargetTool::Playwright | TargetTool::Node => {
            Some(Pipeline::JsTest)
        }
        TargetTool::Tsc
        | TargetTool::Eslint
        | TargetTool::Oxlint
        | TargetTool::Biome
        | TargetTool::Prettier
        | TargetTool::Oxfmt => Some(Pipeline::JsDiag),
        TargetTool::Bun => {
            if bun_subcommand(args) == Some("test") {
                Some(Pipeline::JsTest)
            } else {
                Some(Pipeline::JsPkg)
            }
        }
        TargetTool::Npm
        | TargetTool::Npx
        | TargetTool::Bunx
        | TargetTool::Pnpm
        | TargetTool::Yarn
        | TargetTool::Vite
        | TargetTool::Esbuild
        | TargetTool::Next => Some(Pipeline::JsPkg),
        _ => None,
    }
}

/// Picks the transformer pipeline for `(tool, args, payload)`.
pub fn select_pipeline(tool: TargetTool, args: &[String], payload: &[u8]) -> Pipeline {
    if std::str::from_utf8(payload).is_err() {
        return Pipeline::Passthrough;
    }

    match tool {
        TargetTool::Gh => {
            let (cmd, sub) = gh_positional_subcommands(args);
            let has_json_flag = args
                .iter()
                .any(|a| a == "--json" || a.starts_with("--json="));
            if cmd == "api" {
                let wants_diff = args.iter().any(|a| {
                    let lower = a.to_ascii_lowercase();
                    lower.contains("vnd.github.diff") || lower.contains("vnd.github.patch")
                });
                if wants_diff {
                    return Pipeline::Diff;
                }
                return Pipeline::Json(JsonProfile::GitHub);
            }
            if has_json_flag {
                return Pipeline::Json(JsonProfile::GitHub);
            }
            if cmd == "pr" && sub == "diff" {
                return Pipeline::Diff;
            }
            if matches!(
                (cmd, sub),
                (
                    "pr" | "issue"
                        | "run"
                        | "workflow"
                        | "release"
                        | "repo"
                        | "cache"
                        | "label"
                        | "gist",
                    "list"
                ) | ("pr", "checks" | "status")
                    | ("search", "issues" | "prs" | "code" | "repos" | "commits")
                    | ("status", _)
            ) {
                return Pipeline::List;
            }
            if cmd == "workflow" && sub == "view" {
                let is_yaml = args.iter().any(|a| a == "--yaml" || a == "-y");
                return if is_yaml {
                    Pipeline::Passthrough
                } else {
                    Pipeline::List
                };
            }
            if cmd == "run" && sub == "view" {
                let has_log = args.iter().any(|a| a == "--log" || a == "--log-failed");
                return if has_log {
                    Pipeline::Logs
                } else {
                    Pipeline::List
                };
            }
            if matches!(
                (cmd, sub),
                ("pr", "view" | "comment")
                    | ("issue", "view" | "comment")
                    | ("release" | "repo", "view")
            ) {
                return Pipeline::Markdown;
            }
            Pipeline::Passthrough
        }
        TargetTool::Glab => {
            let (cmd, sub) = glab_positional_subcommands(args);
            let has_json_flag = args.windows(2).any(|w| {
                matches!(
                    (w[0].as_str(), w[1].as_str()),
                    ("-F" | "--output" | "--output-format", "json")
                )
            }) || args.iter().any(|a| {
                matches!(
                    a.as_str(),
                    "--output=json" | "--output-format=json" | "-Fjson"
                )
            });
            if cmd == "api" || has_json_flag {
                return Pipeline::Json(JsonProfile::GitLab);
            }
            if cmd == "mr" && sub == "diff" {
                return Pipeline::Diff;
            }
            if matches!(
                (cmd, sub),
                ("mr" | "issue" | "ci" | "release" | "repo" | "label", "list")
            ) {
                return Pipeline::List;
            }
            if cmd == "ci" && sub == "trace" {
                return Pipeline::Logs;
            }
            if matches!((cmd, sub), ("mr" | "issue" | "release" | "repo", "view")) {
                return Pipeline::Markdown;
            }
            Pipeline::Passthrough
        }
        TargetTool::Kubectl => {
            let (cmd, sub) = kubectl_positional_subcommands(args);
            let output_fmt = args
                .iter()
                .enumerate()
                .find_map(|(idx, arg)| kubectl_output_format(args, idx, arg));
            if output_fmt == Some("json") {
                return Pipeline::Json(JsonProfile::Kubernetes);
            }
            if output_fmt.is_some_and(|fmt| fmt == "yaml") {
                return Pipeline::Passthrough;
            }
            match (cmd, sub) {
                ("logs", _) => Pipeline::Logs,
                ("describe" | "explain", _) => Pipeline::Describe,
                ("get" | "events" | "top" | "api-resources", _) | ("rollout", "history") => {
                    Pipeline::List
                }
                _ => Pipeline::Passthrough,
            }
        }
        TargetTool::Docker => {
            let (cmd, sub) = docker_positional_subcommands(args);
            if docker_format_value(args) == Some("json") || cmd == "inspect" || sub == "inspect" {
                return Pipeline::Json(JsonProfile::Docker);
            }
            if cmd == "logs" || sub == "logs" {
                return Pipeline::Logs;
            }
            if cmd == "info" || (cmd == "system" && sub == "info") {
                return Pipeline::Describe;
            }
            Pipeline::List
        }
        TargetTool::Git => {
            let (cmd, sub) = git_positional_subcommands(args);
            let has_patch = args.iter().any(|a| a == "-p" || a == "--patch");
            match (cmd, sub) {
                ("diff" | "show", _) => Pipeline::Diff,
                ("grep", _) => Pipeline::Search,
                ("stash", "show") if has_patch => Pipeline::Diff,
                ("log", _) if has_patch => Pipeline::Diff,
                ("status" | "log", _) => Pipeline::Git,
                ("branch", _) | ("stash", "list" | "show") => Pipeline::List,
                _ => Pipeline::Passthrough,
            }
        }
        TargetTool::Pytest => Pipeline::Pytest,
        TargetTool::Ruff | TargetTool::Mypy | TargetTool::Pip | TargetTool::Uv => Pipeline::PyTool,
        TargetTool::Cargo => Pipeline::Cargo,
        TargetTool::Go => Pipeline::Go,
        TargetTool::GolangciLint | TargetTool::Terraform | TargetTool::Tofu => Pipeline::Infra,
        TargetTool::Aws => {
            if args.iter().any(|a| a == "s3") && args.iter().any(|a| a == "ls") {
                Pipeline::List
            } else {
                Pipeline::Json(JsonProfile::Generic)
            }
        }
        TargetTool::Gcloud | TargetTool::Az => Pipeline::Json(JsonProfile::Generic),
        TargetTool::Mvn
        | TargetTool::Gradle
        | TargetTool::Ctest
        | TargetTool::Make
        | TargetTool::Ninja => Pipeline::Build,
        TargetTool::Tsc
        | TargetTool::Eslint
        | TargetTool::Oxlint
        | TargetTool::Biome
        | TargetTool::Prettier
        | TargetTool::Oxfmt => Pipeline::JsDiag,
        TargetTool::Npm
        | TargetTool::Npx
        | TargetTool::Bunx
        | TargetTool::Pnpm
        | TargetTool::Yarn
        | TargetTool::Vite
        | TargetTool::Esbuild
        | TargetTool::Next => Pipeline::JsPkg,
        TargetTool::Bun => {
            if bun_subcommand(args) == Some("test") {
                Pipeline::JsTest
            } else {
                Pipeline::JsPkg
            }
        }
        TargetTool::Vitest | TargetTool::Jest | TargetTool::Playwright | TargetTool::Node => {
            Pipeline::JsTest
        }
        TargetTool::Curl | TargetTool::Wget => {
            let body = strip_http_headers_if_present(payload);
            let trimmed = trim_ascii_start(body);
            if trimmed.starts_with(b"{") || trimmed.starts_with(b"[") {
                let profile = if args.iter().any(|a| a.contains("api.github.com")) {
                    JsonProfile::GitHub
                } else if args.iter().any(|a| a.contains("/api/v4/")) {
                    JsonProfile::GitLab
                } else {
                    JsonProfile::Generic
                };
                return Pipeline::Json(profile);
            }
            if looks_like_html(trimmed) {
                return Pipeline::Html;
            }
            if args.iter().any(|a| {
                let lower = a.to_ascii_lowercase();
                lower.contains("raw.githubusercontent.com")
                    || lower.ends_with(".md")
                    || lower.ends_with("/llms.txt")
            }) {
                return Pipeline::Markdown;
            }
            Pipeline::Passthrough
        }
        TargetTool::Rg => {
            let is_file_list = rg_has_file_list_flag(args);
            if is_file_list {
                Pipeline::Fs
            } else {
                Pipeline::Search
            }
        }
        TargetTool::Grep => Pipeline::Search,
        TargetTool::Find | TargetTool::Ls | TargetTool::Tree => Pipeline::Fs,
        TargetTool::Unknown => Pipeline::Passthrough,
    }
}

/// Selects a pipeline for `tkr pipe` from explicit flags (`--json`, `--html`, `--md`,
/// `--log`, `--diff`, `--list`) or by auto-sniffing `payload`.
pub fn sniff_pipe_pipeline(args: &[String], payload: &[u8]) -> Pipeline {
    for arg in args {
        match arg.as_str() {
            "--json" => return Pipeline::Json(JsonProfile::Generic),
            "--html" => return Pipeline::Html,
            "--md" | "--markdown" => return Pipeline::Markdown,
            "--log" | "--logs" => return Pipeline::Logs,
            "--diff" => return Pipeline::Diff,
            "--list" => return Pipeline::List,
            _ => {}
        }
    }

    if std::str::from_utf8(payload).is_err() {
        return Pipeline::Passthrough;
    }

    let body = strip_http_headers_if_present(payload);
    let trimmed = trim_ascii_start(body);
    if trimmed.is_empty() {
        return Pipeline::Passthrough;
    }

    let is_json_array_like = trimmed.starts_with(b"[")
        && (trimmed.len() == 1
            || matches!(
                trimmed[1],
                b'{' | b'[' | b'"' | b']' | b' ' | b'\n' | b'\r' | b'\t' | b'0'..=b'9'
            ))
        && !(trimmed.len() >= 6
            && trimmed[1..5].iter().all(|c| c.is_ascii_digit())
            && trimmed[5] == b'-');
    if trimmed.starts_with(b"{") || is_json_array_like {
        return Pipeline::Json(JsonProfile::Generic);
    }

    let sample_len = trimmed.len().min(4096);
    let sample = String::from_utf8_lossy(&trimmed[..sample_len]);

    if sample.starts_with("diff --git ") || sample.contains("\ndiff --git ") {
        return Pipeline::Diff;
    }
    if sample.contains("\x1b[")
        || sample.contains("\x1b]")
        || sample.contains("##[group]")
        || sample.contains("##[error]")
        || has_rfc3339_timestamp(&sample)
    {
        return Pipeline::Logs;
    }
    if looks_like_html(trimmed) {
        return Pipeline::Html;
    }
    if sample.contains("<!--")
        || sample.contains("<details")
        || sample.contains("<svg")
        || sample.contains("data:image/")
        || sample.contains("img.shields.io")
    {
        return Pipeline::Markdown;
    }

    Pipeline::Passthrough
}

/// Checks the first five lines for an RFC3339 timestamp prefix (`YYYY-MM-DDTHH:MM:SS...`).
fn has_rfc3339_timestamp(sample: &str) -> bool {
    sample
        .lines()
        .take(5)
        .any(crate::transformer::logs::starts_with_rfc3339_timestamp)
}

/// Strips all leading `HTTP/...` response header blocks (`curl -i` / `curl -iL`)
/// supporting both CRLF (`\r\n\r\n`) and LF (`\n\n`) terminators.
pub(crate) fn strip_http_headers_if_present(mut payload: &[u8]) -> &[u8] {
    while payload.starts_with(b"HTTP/") {
        let crlf = payload.windows(4).position(|w| w == b"\r\n\r\n");
        let lf = payload.windows(2).position(|w| w == b"\n\n");
        match (crlf, lf) {
            (Some(c), Some(l)) if c <= l => payload = &payload[c + 4..],
            (_, Some(l)) => payload = &payload[l + 2..],
            (Some(c), None) => payload = &payload[c + 4..],
            (None, None) => break,
        }
    }
    payload
}

/// Returns a slice with leading ASCII whitespace skipped.
fn trim_ascii_start(bytes: &[u8]) -> &[u8] {
    let idx = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    &bytes[idx..]
}

fn bun_subcommand(args: &[String]) -> Option<&str> {
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(arg.as_str(), "--cwd" | "--filter" | "-c" | "--config") {
            skip_next = true;
            continue;
        }
        if !arg.starts_with('-') {
            return Some(arg.as_str());
        }
    }
    None
}

fn rg_has_file_list_flag(args: &[String]) -> bool {
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg == "--" {
            break;
        }
        if matches!(arg.as_str(), "--files" | "-l" | "--files-with-matches") {
            return true;
        }
        if matches!(
            arg.as_str(),
            "-e" | "--regexp"
                | "-f"
                | "--file"
                | "-g"
                | "--glob"
                | "-t"
                | "--type"
                | "-T"
                | "--type-not"
                | "-r"
                | "--replace"
                | "-A"
                | "-B"
                | "-C"
                | "-d"
                | "-M"
                | "-j"
        ) {
            skip_next = true;
            continue;
        }
        if arg.starts_with('-') && !arg.starts_with("--") && arg.len() > 1 {
            for ch in arg[1..].chars() {
                if ch == 'l' {
                    return true;
                }
                if matches!(
                    ch,
                    'e' | 'f' | 'g' | 't' | 'T' | 'A' | 'B' | 'C' | 'd' | 'M' | 'j' | 'r'
                ) {
                    break;
                }
            }
        }
    }
    false
}

/// Checks the first 1 KB (case-insensitively) for common root or block HTML tags.
fn looks_like_html(bytes: &[u8]) -> bool {
    let sample_len = bytes.len().min(1024);
    let sample = String::from_utf8_lossy(&bytes[..sample_len]).to_ascii_lowercase();
    sample.contains("<!doctype")
        || sample.contains("<html")
        || sample.contains("<head")
        || sample.contains("<body")
        || sample.contains("<main")
        || sample.contains("<article")
        || sample.contains("<div")
}
