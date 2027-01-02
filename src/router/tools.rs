//! Tool-specific flag parsers and allowlist predicates for `gh`, `glab`, `kubectl`, `curl`, and `wget`.

mod fs;
mod infra;
mod js;
pub(super) use fs::*;
pub(super) use infra::*;
pub(super) use js::*;

/// Extracts the first two positional subcommands from `args`, skipping flags and
/// flag-value pairs matched by `takes_value`.
fn two_positional_subcommands(args: &[String], takes_value: fn(&str) -> bool) -> (&str, &str) {
    let mut first = "";
    let mut second = "";
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg.starts_with('-') {
            if takes_value(arg.as_str()) {
                skip_next = true;
            }
            continue;
        }
        if first.is_empty() {
            first = arg.as_str();
        } else {
            second = arg.as_str();
            break;
        }
    }
    (first, second)
}

fn gh_flag_takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "-R" | "--repo"
            | "-C"
            | "--hostname"
            | "-X"
            | "--method"
            | "-F"
            | "-f"
            | "--field"
            | "--raw-field"
            | "--input"
            | "-H"
            | "--header"
    )
}

fn glab_flag_takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "-R" | "--repo"
            | "-g"
            | "--group"
            | "-X"
            | "--method"
            | "-F"
            | "--field"
            | "--output"
            | "--output-format"
            | "-H"
            | "--header"
            | "-b"
            | "--branch"
            | "-p"
            | "--pipeline-id"
            | "-P"
            | "--per-page"
    )
}

fn kubectl_flag_takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "-n" | "--namespace"
            | "-c"
            | "--container"
            | "--context"
            | "--cluster"
            | "--user"
            | "--kubeconfig"
            | "-s"
            | "--server"
            | "-o"
            | "--output"
            | "-l"
            | "--selector"
            | "--field-selector"
            | "--tail"
            | "--since"
            | "--since-time"
            | "--sort-by"
            | "--chunk-size"
            | "--request-timeout"
            | "-v"
            | "--v"
    )
}

/// Extracts the first two positional subcommands from `gh` arguments (e.g. `("pr", "view")`).
pub(crate) fn gh_positional_subcommands(args: &[String]) -> (&str, &str) {
    two_positional_subcommands(args, gh_flag_takes_value)
}

/// Returns true when `gh api` specifies a non-GET HTTP method (`-X POST`, `--method=DELETE`, etc.)
/// or implicit POST flags (`-f`, `--raw-field`, `-F`, `--field`, `--input`) without explicit `-X GET`.
fn gh_api_is_mutating(args: &[String]) -> bool {
    let mut has_explicit_get = false;
    let mut has_implicit_post = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let method = if arg == "-X" || arg == "--method" {
            iter.next().map(String::as_str)
        } else if let Some(m) = arg.strip_prefix("--method=") {
            Some(m)
        } else {
            arg.strip_prefix("-X").filter(|&m| !m.is_empty())
        };
        if let Some(m) = method {
            if m.eq_ignore_ascii_case("GET") {
                has_explicit_get = true;
            } else {
                return true;
            }
            continue;
        }
        if matches!(
            arg.as_str(),
            "-f" | "--raw-field" | "-F" | "--field" | "--input"
        ) || arg.starts_with("--raw-field=")
            || arg.starts_with("--field=")
            || arg.starts_with("--input=")
        {
            has_implicit_post = true;
        }
    }
    has_implicit_post && !has_explicit_get
}

/// Returns true when `gh api graphql` / `glab api graphql` only executes read-only queries
/// (no explicit non-GET/POST method, no `--input` body file, no `@file` query, and no `mutation`).
fn api_is_readonly_graphql(args: &[String], is_glab: bool) -> bool {
    let (_, sub) = if is_glab {
        glab_positional_subcommands(args)
    } else {
        gh_positional_subcommands(args)
    };
    if sub != "graphql" {
        return false;
    }
    let mut saw_query = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let a = arg.as_str();
        if a == "--input" || a.starts_with("--input=") {
            return false;
        }
        if matches!(a, "-X" | "--method") {
            if let Some(m) = iter.next()
                && !m.eq_ignore_ascii_case("GET")
                && !m.eq_ignore_ascii_case("POST")
            {
                return false;
            }
            continue;
        }
        if let Some(m) = a.strip_prefix("--method=")
            && !m.eq_ignore_ascii_case("GET")
            && !m.eq_ignore_ascii_case("POST")
        {
            return false;
        }
        let field = if matches!(a, "-f" | "-F" | "--field" | "--raw-field") {
            iter.next().map(String::as_str)
        } else {
            a.strip_prefix("--field=")
                .or_else(|| a.strip_prefix("--raw-field="))
        };
        if let Some(kv) = field
            && let Some(q) = kv.strip_prefix("query=")
        {
            if q.trim_start().starts_with('@') {
                return false;
            }
            saw_query = true;
            if q.to_ascii_lowercase().contains("mutation") {
                return false;
            }
        }
    }
    saw_query
}

/// Returns true when the `gh` subcommand is on `tkr`'s compaction allowlist.
pub(super) fn is_gh_allowlisted(args: &[String]) -> bool {
    let (cmd, sub) = gh_positional_subcommands(args);
    if cmd == "api" && gh_api_is_mutating(args) && !api_is_readonly_graphql(args, false) {
        return false;
    }
    matches!(
        (cmd, sub),
        ("api", _)
            | (
                "pr",
                "view" | "comment" | "diff" | "list" | "checks" | "status"
            )
            | ("issue", "view" | "comment" | "list")
            | ("run", "view" | "list")
            | ("workflow", "list" | "view")
            | ("search", "issues" | "prs" | "code" | "repos" | "commits")
            | ("release", "view" | "list")
            | ("repo", "view" | "list")
            | ("cache" | "label" | "gist", "list")
            | ("status", _)
    )
}

/// Extracts the first two positional subcommands from `glab` arguments.
pub(crate) fn glab_positional_subcommands(args: &[String]) -> (&str, &str) {
    two_positional_subcommands(args, glab_flag_takes_value)
}

/// Returns true when the `glab` subcommand is on `tkr`'s compaction allowlist.
pub(super) fn is_glab_allowlisted(args: &[String]) -> bool {
    let (cmd, sub) = glab_positional_subcommands(args);
    if cmd == "api" && gh_api_is_mutating(args) && !api_is_readonly_graphql(args, true) {
        return false;
    }
    matches!(
        (cmd, sub),
        ("api", _)
            | ("mr", "view" | "diff" | "list" | "note")
            | ("issue", "view" | "list" | "note")
            | ("ci", "trace" | "list" | "status" | "get")
            | ("release", "view" | "list")
            | ("repo", "view" | "list")
            | ("label", "list")
    )
}

/// Extracts the `-o <fmt>` / `--output=<fmt>` value when `arg` is an output flag.
pub(super) fn kubectl_output_format<'a>(
    args: &'a [String],
    idx: usize,
    arg: &'a str,
) -> Option<&'a str> {
    if arg == "-o" || arg == "--output" {
        return args.get(idx + 1).map(String::as_str);
    }
    if let Some(rest) = arg.strip_prefix("--output=") {
        return Some(rest);
    }
    if let Some(rest) = arg.strip_prefix("-o")
        && !rest.is_empty()
    {
        return Some(rest.strip_prefix('=').unwrap_or(rest));
    }
    None
}

/// Extracts the first two positional subcommands from `kubectl` arguments (e.g. `("rollout", "history")`).
pub(super) fn kubectl_positional_subcommands(args: &[String]) -> (&str, &str) {
    two_positional_subcommands(args, kubectl_flag_takes_value)
}

/// Returns true when the `kubectl` subcommand is a read-only command on `tkr`'s allowlist.
pub(super) fn is_kubectl_allowlisted(args: &[String]) -> bool {
    matches!(
        kubectl_positional_subcommands(args),
        (
            "get"
                | "describe"
                | "logs"
                | "events"
                | "top"
                | "api-resources"
                | "cluster-info"
                | "explain",
            _
        ) | ("rollout", "history" | "status")
    )
}

fn docker_flag_takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "-H" | "--host"
            | "-c"
            | "--context"
            | "-l"
            | "--log-level"
            | "--config"
            | "-p"
            | "--project-name"
            | "--env-file"
            | "--profile"
            | "--format"
            | "--filter"
            | "-n"
            | "--tail"
            | "--since"
            | "--until"
    )
}

/// Extracts the `--format <fmt>` / `--format=<fmt>` value when present in `docker` args.
pub(super) fn docker_format_value(args: &[String]) -> Option<&str> {
    for (idx, arg) in args.iter().enumerate() {
        if arg == "--format" {
            return args.get(idx + 1).map(String::as_str);
        }
        if let Some(rest) = arg.strip_prefix("--format=") {
            return Some(rest);
        }
    }
    None
}

fn docker_compose_flag_takes_value(flag: &str) -> bool {
    flag == "-f" || flag == "--file" || docker_flag_takes_value(flag)
}

/// Extracts the first two positional subcommands from `docker` arguments (e.g. `("compose", "logs")`).
pub(super) fn docker_positional_subcommands(args: &[String]) -> (&str, &str) {
    let first = two_positional_subcommands(args, docker_flag_takes_value).0;
    if first == "compose" {
        return two_positional_subcommands(args, docker_compose_flag_takes_value);
    }
    two_positional_subcommands(args, docker_flag_takes_value)
}

/// Returns true when the `docker` subcommand is a read-only command on `tkr`'s allowlist.
pub(super) fn is_docker_allowlisted(args: &[String]) -> bool {
    let (cmd, sub) = docker_positional_subcommands(args);
    if cmd == "stats" {
        // Without `--no-stream`, `docker stats` streams indefinitely.
        return args.iter().any(|a| a == "--no-stream");
    }
    matches!(
        (cmd, sub),
        (
            "ps" | "images" | "logs" | "inspect" | "top" | "diff" | "history" | "info" | "search",
            _
        ) | ("compose", "ps" | "ls" | "images" | "top" | "logs")
            | (
                "container"
                    | "image"
                    | "network"
                    | "volume"
                    | "context"
                    | "node"
                    | "service"
                    | "stack"
                    | "builder",
                "ls" | "ps"
            )
            | ("container" | "image" | "network" | "volume", "inspect")
            | ("container", "logs" | "top" | "diff")
            | ("image", "history")
            | ("system", "df" | "info")
    )
}

fn git_flag_takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "-C" | "-c"
            | "--git-dir"
            | "--work-tree"
            | "--namespace"
            | "--super-prefix"
            | "--config-env"
    )
}

/// Extracts the first two positional subcommands from `git` arguments (e.g. `("stash", "list")`).
pub(crate) fn git_positional_subcommands(args: &[String]) -> (&str, &str) {
    two_positional_subcommands(args, git_flag_takes_value)
}

/// Finds the index of the first positional `git` subcommand, skipping leading global flags.
fn git_subcommand_index(args: &[String]) -> Option<usize> {
    let mut skip_next = false;
    for (idx, arg) in args.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg.starts_with('-') {
            if git_flag_takes_value(arg.as_str()) {
                skip_next = true;
            }
            continue;
        }
        return Some(idx);
    }
    None
}

/// Returns true when `branch_args` (everything after `git ... branch`) is strictly read-only.
fn is_readonly_git_branch(branch_args: &[String]) -> bool {
    let mut is_list = false;
    let mut has_positional = false;
    let mut skip_next = false;
    let mut after_double_dash = false;

    for arg in branch_args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if !after_double_dash && arg == "--" {
            after_double_dash = true;
            continue;
        }
        if !after_double_dash && arg.starts_with('-') {
            let s = arg.as_str();
            if matches!(
                s,
                "-d" | "-D"
                    | "-m"
                    | "-M"
                    | "-c"
                    | "-C"
                    | "-f"
                    | "-u"
                    | "--force"
                    | "--delete"
                    | "--move"
                    | "--copy"
                    | "--set-upstream-to"
                    | "--unset-upstream"
                    | "--edit-description"
                    | "--create-reflog"
                    | "--track"
                    | "--no-track"
            ) || s.starts_with("--set-upstream-to=")
            {
                return false;
            }
            if !s.starts_with("--") {
                if s[1..]
                    .chars()
                    .any(|c| matches!(c, 'd' | 'D' | 'm' | 'M' | 'c' | 'C' | 'f' | 'u'))
                {
                    return false;
                }
                if s[1..].contains('l') {
                    is_list = true;
                }
                continue;
            }
            if s == "--list" {
                is_list = true;
                continue;
            }
            if matches!(
                s,
                "--contains"
                    | "--no-contains"
                    | "--merged"
                    | "--no-merged"
                    | "--points-at"
                    | "--sort"
                    | "--format"
                    | "--column"
                    | "--abbrev"
                    | "--color"
            ) {
                skip_next = true;
            }
            continue;
        }
        has_positional = true;
    }

    !has_positional || is_list
}

/// Returns true when the `git` subcommand is a read-only command on `tkr`'s allowlist.
pub(super) fn is_git_allowlisted(args: &[String]) -> bool {
    let (cmd, sub) = git_positional_subcommands(args);
    if cmd == "branch" {
        return git_subcommand_index(args)
            .is_some_and(|idx| is_readonly_git_branch(&args[idx + 1..]));
    }
    if cmd == "grep" {
        return !args.iter().any(|a| {
            matches!(
                a.as_str(),
                "-c" | "--count" | "-l" | "--files-with-matches" | "-q" | "--quiet"
            )
        });
    }
    matches!(
        (cmd, sub),
        ("diff" | "show" | "log" | "status", _) | ("stash", "list" | "show")
    )
}

/// Returns true when `pytest` should bypass compaction (help, version, interactive debugging,
/// `--collect-only`, fixture/marker dumps, or `-s`/`--capture=no`).
pub(super) fn pytest_should_bypass(args: &[String]) -> bool {
    args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-V"
                | "--collect-only"
                | "--co"
                | "--fixtures"
                | "--markers"
                | "--setup-show"
                | "--setup-plan"
                | "--pdb"
                | "--trace"
                | "-s"
                | "--capture=no"
        )
    })
}

/// Returns true when `go` should bypass compaction — only `test`, `build`, `vet`, and `doc`
/// without `-json`, `--help`, `-h`, or `version` are allowlisted.
pub(super) fn go_should_bypass(args: &[String]) -> bool {
    let mut subcommand: Option<&str> = None;
    for arg in args {
        if matches!(arg.as_str(), "--help" | "-h" | "-json") {
            return true;
        }
        if subcommand.is_none() && !arg.starts_with('-') {
            subcommand = Some(arg.as_str());
        }
    }
    !matches!(subcommand, Some("test" | "build" | "vet" | "doc"))
}

/// Returns true when `ruff` should bypass compaction — only `check` (default text format,
/// non-mutating) and `format --check` are allowlisted.
pub(super) fn ruff_should_bypass(args: &[String]) -> bool {
    let mut subcommand: Option<&str> = None;
    let mut has_check = false;
    let mut skip_next = false;

    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-V"
                | "--watch"
                | "-w"
                | "--fix"
                | "--fix-only"
                | "--add-noqa"
                | "--show-files"
                | "--show-settings"
                | "-q"
                | "--quiet"
                | "--silent"
                | "--statistics"
        ) {
            return true;
        }
        if matches!(arg.as_str(), "--output-file" | "-o") {
            return true;
        }
        if arg == "--output-format" {
            return true;
        }
        if arg.starts_with("--output-format=") {
            return true;
        }
        if arg == "--check" {
            has_check = true;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--config"
                | "--select"
                | "--ignore"
                | "--extend-select"
                | "--extend-ignore"
                | "--target-version"
        ) {
            skip_next = true;
            continue;
        }
        if subcommand.is_none() && !arg.starts_with('-') {
            subcommand = Some(arg.as_str());
        }
    }

    match subcommand {
        Some("check") => false,
        Some("format") => !has_check,
        _ => true,
    }
}

/// Returns true when `mypy` should bypass compaction (machine-readable or report flags).
pub(super) fn mypy_should_bypass(args: &[String]) -> bool {
    args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-V"
                | "--output"
                | "--junit-xml"
                | "--html-report"
                | "--txt-report"
                | "--cobertura-xml-report"
                | "--any-exprs-report"
                | "--linecoverage-report"
                | "--linecount-report"
                | "--lineprecision-report"
                | "--linechecking-report"
        ) || arg.starts_with("--output=")
            || arg.starts_with("--junit-xml=")
            || arg.starts_with("--html-report=")
    })
}

/// Returns true when `pip`/`pip3` should bypass compaction — only `list` (table format)
/// and `install` (noise stripping, keeping all errors/conflicts) are allowlisted.
pub(super) fn pip_should_bypass(args: &[String]) -> bool {
    let mut subcommand: Option<&str> = None;
    let mut skip_next = false;

    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-V" | "-q" | "--quiet" | "--report"
        ) {
            return true;
        }
        if let Some(fmt) = arg.strip_prefix("--format=") {
            if !matches!(fmt, "columns") {
                return true;
            }
            continue;
        }
        if arg == "--format" {
            return true;
        }
        if matches!(
            arg.as_str(),
            "--python" | "-r" | "--requirement" | "-c" | "--constraint" | "-i" | "--index-url"
        ) {
            skip_next = true;
            continue;
        }
        if subcommand.is_none() && !arg.starts_with('-') {
            subcommand = Some(arg.as_str());
        }
    }

    !matches!(subcommand, Some("list" | "install"))
}

/// Returns true when `uv` should bypass compaction — only `sync`, `pip list`,
/// `pip install`, and `pip check` are allowlisted.
pub(super) fn uv_should_bypass(args: &[String]) -> bool {
    let mut sub1: Option<&str> = None;
    let mut sub2: Option<&str> = None;
    let mut skip_next = false;

    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-V" | "-q" | "--quiet"
        ) {
            return true;
        }
        if arg == "--format" || arg.starts_with("--format=") {
            return true;
        }
        if matches!(
            arg.as_str(),
            "--python" | "-p" | "--directory" | "--project" | "-C"
        ) {
            skip_next = true;
            continue;
        }
        if !arg.starts_with('-') {
            if sub1.is_none() {
                sub1 = Some(arg.as_str());
            } else if sub2.is_none() {
                sub2 = Some(arg.as_str());
            }
        }
    }

    !matches!(
        (sub1, sub2),
        (Some("sync"), _) | (Some("pip"), Some("list" | "install" | "check"))
    )
}

/// Returns true when `cargo` invocation is on the read-only/safe allowlist
/// (`test`/`t`, `build`/`b`, `check`/`c`, `clippy`, `doc`, `bench`, `fmt --check`)
/// and has no bypass flags (`--help`, `--version`, `--message-format=json*`, `--quiet`, `--nocapture`, `--list`).
pub(super) fn cargo_should_bypass(args: &[String]) -> bool {
    let mut subcommand: Option<&str> = None;
    let mut has_check = false;
    let mut after_double_dash = false;
    let mut skip_next = false;

    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if after_double_dash {
            if arg == "--check" {
                has_check = true;
                continue;
            }
            if matches!(arg.as_str(), "--nocapture" | "--list" | "--help" | "-h") {
                return true;
            }
            continue;
        }
        if arg == "--" {
            after_double_dash = true;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-V" | "--quiet" | "-q" | "--open" | "--fix"
        ) {
            return true;
        }
        if arg == "--check" {
            has_check = true;
            continue;
        }
        if arg.starts_with("--message-format") {
            if arg.contains("json") || arg == "--message-format" {
                return true;
            }
            continue;
        }
        // Skip global cargo flags that take a separate value before the subcommand.
        if subcommand.is_none()
            && matches!(
                arg.as_str(),
                "--manifest-path" | "--config" | "-Z" | "--color" | "-C"
            )
        {
            skip_next = true;
            continue;
        }
        if subcommand.is_none() && !arg.starts_with('-') {
            // Allow toolchain selector like `+nightly` before subcommand.
            if arg.starts_with('+') {
                continue;
            }
            subcommand = Some(arg.as_str());
        }
    }

    match subcommand {
        Some("test" | "t" | "build" | "b" | "check" | "c" | "clippy" | "doc" | "bench") => false,
        Some("fmt") => !has_check,
        _ => true,
    }
}

/// Returns true when `curl` flags write to a file, upload, inspect headers, or print metadata.
pub(super) fn curl_has_bypass_flag(args: &[String]) -> bool {
    for arg in args {
        if arg == "--" {
            break;
        }
        if matches!(
            arg.as_str(),
            "-o" | "--output"
                | "-O"
                | "--remote-name"
                | "-I"
                | "--head"
                | "-T"
                | "--upload-file"
                | "-w"
                | "--write-out"
                | "-h"
                | "--help"
                | "-V"
                | "--version"
        ) || arg.starts_with("--output=")
        {
            return true;
        }
        // Handle bundled short flags like `-sI`, `-sLo`, or `-ofile.html`,
        // stopping before attached values for value-taking short flags like `-XPOST`, `-HOrigin:...`.
        if arg.starts_with('-') && !arg.starts_with("--") {
            for c in arg[1..].chars() {
                if matches!(c, 'o' | 'O' | 'I' | 'T' | 'w') {
                    return true;
                }
                if matches!(
                    c,
                    'X' | 'H' | 'd' | 'F' | 'u' | 'A' | 'e' | 'b' | 'c' | 'x' | 'U' | 'm' | 'K'
                ) {
                    break;
                }
            }
        }
    }
    false
}

/// Returns true when `wget` should bypass compaction (file output, `--spider`, `--help`, `-V`).
pub(super) fn wget_should_bypass(args: &[String]) -> bool {
    // Only compact when writing to stdout (`-O-`, `-O -`, `-qO-`, `--output-document=-`).
    let writes_stdout = args.iter().enumerate().any(|(idx, arg)| {
        arg == "-O-"
            || (arg.starts_with('-') && !arg.starts_with("--") && arg.ends_with("O-"))
            || ((arg == "-O" || arg == "--output-document")
                && args.get(idx + 1).is_some_and(|next| next == "-"))
            || arg == "--output-document=-"
    });
    let has_bypass_flag = args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--spider" | "-h" | "--help" | "-V" | "--version"
        )
    });
    !writes_stdout || has_bypass_flag
}
