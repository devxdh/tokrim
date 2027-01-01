//! Allowlist and bypass parsers for JavaScript/TypeScript test runners, diagnostic tools,
//! package managers, script runners, and bundlers.

/// Returns true when `tsc` should bypass compaction (watch, showConfig, listFiles, init, help, version).
pub(in crate::router) fn tsc_should_bypass(args: &[String]) -> bool {
    args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-v"
                | "--watch"
                | "-w"
                | "--showConfig"
                | "--listFiles"
                | "--listFilesOnly"
                | "--init"
                | "--all"
        )
    })
}

/// Returns true when `eslint` should bypass compaction (fix, json/machine format, print-config, debug, help, version).
pub(in crate::router) fn eslint_should_bypass(args: &[String]) -> bool {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-v"
                | "--fix"
                | "--fix-dry-run"
                | "--print-config"
                | "--debug"
                | "--stdin"
                | "--output-file"
                | "-o"
        ) || arg.starts_with("--format=json")
            || arg.starts_with("--format=junit")
            || arg.starts_with("--format=checkstyle")
            || arg.starts_with("--format=sarif")
            || arg.starts_with("--format=unix")
            || arg.starts_with("-f=json")
            || arg.starts_with("-fjson")
            || arg.starts_with("--output-file=")
        {
            return true;
        }
        if matches!(arg.as_str(), "--format" | "-f")
            && iter.next().is_some_and(|v| {
                matches!(
                    v.as_str(),
                    "json" | "json-with-metadata" | "junit" | "checkstyle" | "sarif" | "unix"
                ) || v.contains("json")
            })
        {
            return true;
        }
    }
    false
}

/// Returns true when `biome` should bypass compaction — only read-only `check`/`lint`/`format`
/// without `--write`/`--apply`/`--fix`/`--json`/`--reporter=json` are allowlisted.
pub(in crate::router) fn biome_should_bypass(args: &[String]) -> bool {
    let mut subcommand: Option<&str> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-V"
                | "--write"
                | "--apply"
                | "--apply-unsafe"
                | "--fix"
                | "--json"
        ) || arg.starts_with("--reporter=json")
            || arg.starts_with("--reporter=github")
            || arg.starts_with("--reporter=junit")
            || arg.starts_with("--reporter=summary")
        {
            return true;
        }
        if arg == "--reporter"
            && iter
                .next()
                .is_some_and(|v| matches!(v.as_str(), "json" | "github" | "junit" | "summary"))
        {
            return true;
        }
        if arg == "--config-path" {
            let _ = iter.next();
            continue;
        }
        if subcommand.is_none() && !arg.starts_with('-') {
            subcommand = Some(arg.as_str());
        }
    }
    !matches!(subcommand, Some("check" | "lint" | "format" | "ci"))
}

/// Returns true when `prettier` should bypass compaction — only `--check`/`-c`/`--list-different`/`-l`
/// without `--write`/`-w` are allowlisted.
pub(in crate::router) fn prettier_should_bypass(args: &[String]) -> bool {
    let mut is_check = false;
    for arg in args {
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "--write" | "-w"
        ) {
            return true;
        }
        if matches!(arg.as_str(), "--check" | "-c" | "--list-different" | "-l") {
            is_check = true;
        }
    }
    !is_check
}

/// Returns true when `vitest` should bypass compaction (help, version, watch/ui, json output).
pub(in crate::router) fn vitest_should_bypass(args: &[String]) -> bool {
    if args
        .iter()
        .find(|a| !a.starts_with('-'))
        .is_some_and(|s| s == "watch")
    {
        return true;
    }
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-v"
                | "--watch"
                | "-w"
                | "--ui"
                | "--open"
                | "--json"
                | "--list"
        ) || arg.starts_with("--reporter=json")
            || arg.starts_with("--reporter=junit")
            || arg.starts_with("--reporter=tap")
            || arg.starts_with("--reporter=github-actions")
            || arg.starts_with("--outputFile")
        {
            return true;
        }
        if arg == "--reporter"
            && iter
                .next()
                .is_some_and(|v| matches!(v.as_str(), "json" | "junit" | "tap" | "github-actions"))
        {
            return true;
        }
    }
    false
}

/// Returns true when `jest` should bypass compaction (help, version, watch, json, listTests).
pub(in crate::router) fn jest_should_bypass(args: &[String]) -> bool {
    args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-v"
                | "--watch"
                | "--watchAll"
                | "--json"
                | "--listTests"
                | "--showConfig"
        ) || arg.starts_with("--outputFile")
    })
}

/// Returns true when a script name is a long-running dev/watch server that should bypass compaction.
fn is_interactive_js_script(name: &str) -> bool {
    matches!(
        name,
        "dev" | "start" | "serve" | "watch" | "preview" | "storybook"
    ) || name.starts_with("dev:")
        || name.starts_with("start:")
        || name.starts_with("watch:")
}

/// Returns true when `npm` should bypass compaction (only `test`, non-dev `run <script>`,
/// `audit`, `outdated`, and `install`/`i`/`ci` without `--json` / `--watch`).
pub(in crate::router) fn npm_should_bypass(args: &[String]) -> bool {
    let mut sub: Option<&str> = None;
    let mut script: Option<&str> = None;
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "--watch" | "--json"
        ) {
            return true;
        }
        if matches!(arg.as_str(), "--prefix" | "-C" | "--workspace" | "-w") {
            skip_next = true;
            continue;
        }
        if !arg.starts_with('-') {
            if sub.is_none() {
                sub = Some(arg.as_str());
            } else if script.is_none() {
                script = Some(arg.as_str());
            }
        }
    }
    match sub {
        Some("test" | "t" | "audit" | "outdated" | "install" | "i" | "ci") => false,
        Some("run" | "run-script") => script.is_none_or(is_interactive_js_script),
        _ => true,
    }
}

/// Returns true when `oxlint` should bypass compaction (fix, machine/agent formats,
/// init, print-config, debug, lsp, rules, help, version).
pub(in crate::router) fn oxlint_should_bypass(args: &[String]) -> bool {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-V"
                | "--fix"
                | "--fix-suggestions"
                | "--fix-dangerously"
                | "--init"
                | "--print-config"
                | "--debug"
                | "--lsp"
                | "--rules"
        ) || is_oxlint_machine_format_eq(arg)
        {
            return true;
        }
        if matches!(arg.as_str(), "--format" | "-f")
            && iter.next().is_some_and(|v| {
                matches!(
                    v.as_str(),
                    "json"
                        | "junit"
                        | "checkstyle"
                        | "sarif"
                        | "unix"
                        | "github"
                        | "gitlab"
                        | "agent"
                ) || v.contains("json")
            })
        {
            return true;
        }
    }
    false
}

fn is_oxlint_machine_format_eq(arg: &str) -> bool {
    let val = arg
        .strip_prefix("--format=")
        .or_else(|| arg.strip_prefix("-f="))
        .or_else(|| {
            if arg.starts_with("-f") && arg.len() > 2 && !arg.starts_with("--") {
                Some(&arg[2..])
            } else {
                None
            }
        });
    val.is_some_and(|v| {
        matches!(
            v,
            "json" | "junit" | "checkstyle" | "sarif" | "unix" | "github" | "gitlab" | "agent"
        ) || v.contains("json")
    })
}

/// Returns true when `oxfmt` should bypass compaction — only read-only `--check` or
/// `--list-different` without `--write`/`--init`/`--migrate`/`--lsp`/`--stdin-filepath` are allowlisted.
pub(in crate::router) fn oxfmt_should_bypass(args: &[String]) -> bool {
    let mut is_read_only = false;
    for arg in args {
        if matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-V"
                | "--write"
                | "--init"
                | "--migrate"
                | "--lsp"
                | "--stdin-filepath"
        ) || arg.starts_with("--stdin-filepath=")
        {
            return true;
        }
        if matches!(arg.as_str(), "--check" | "--list-different") {
            is_read_only = true;
        }
    }
    !is_read_only
}

/// Returns true when `playwright` should bypass compaction — only non-interactive
/// `playwright test` runs without UI/debug/headed/list or machine/HTML reporters are allowlisted.
pub(in crate::router) fn playwright_should_bypass(args: &[String]) -> bool {
    let mut sub: Option<&str> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-V" | "--ui" | "--debug" | "--headed" | "--list"
        ) || arg.starts_with("--reporter=json")
            || arg.starts_with("--reporter=junit")
            || arg.starts_with("--reporter=html")
            || arg.starts_with("--reporter=blob")
            || arg.starts_with("--reporter=github")
        {
            return true;
        }
        if arg == "--reporter"
            && iter.next().is_some_and(|v| {
                matches!(v.as_str(), "json" | "junit" | "html" | "blob" | "github")
            })
        {
            return true;
        }
        if sub.is_none() && !arg.starts_with('-') {
            sub = Some(arg.as_str());
        }
    }
    sub != Some("test")
}

/// Returns true when `npx` should bypass compaction — only allowlists delegating to known `tkr` tools.
pub(in crate::router) fn npx_should_bypass(args: &[String]) -> bool {
    let mut skip_next = false;
    for (idx, arg) in args.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(arg.as_str(), "--help" | "-h" | "--version" | "-v") {
            return true;
        }
        if matches!(arg.as_str(), "-p" | "--package" | "-c" | "--call") {
            skip_next = true;
            continue;
        }
        if arg.starts_with('-') {
            continue;
        }
        let rest = &args[idx + 1..];
        return match arg.as_str() {
            "tsc" => tsc_should_bypass(rest),
            "eslint" => eslint_should_bypass(rest),
            "oxlint" => oxlint_should_bypass(rest),
            "biome" => biome_should_bypass(rest),
            "prettier" => prettier_should_bypass(rest),
            "oxfmt" => oxfmt_should_bypass(rest),
            "vitest" => vitest_should_bypass(rest),
            "jest" => jest_should_bypass(rest),
            "playwright" => playwright_should_bypass(rest),
            "vite" => vite_should_bypass(rest),
            "esbuild" => esbuild_should_bypass(rest),
            "next" => next_should_bypass(rest),
            _ => true,
        };
    }
    true
}

/// Returns true when `bunx` should bypass compaction — reuses `npx` allowlist delegation.
pub(in crate::router) fn bunx_should_bypass(args: &[String]) -> bool {
    npx_should_bypass(args)
}

/// Returns true when `pnpm` should bypass compaction (allows `test`/`t`, `lint`, `typecheck`,
/// `build`, non-dev `run <script>`, `exec <known>`, `audit`, `outdated`, `install`/`i`).
pub(in crate::router) fn pnpm_should_bypass(args: &[String]) -> bool {
    let mut pos: Vec<(usize, &str)> = Vec::new();
    let mut skip_next = false;
    for (idx, arg) in args.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "--watch" | "--json"
        ) {
            return true;
        }
        if matches!(arg.as_str(), "--filter" | "-F" | "-C" | "--dir") {
            skip_next = true;
            continue;
        }
        if !arg.starts_with('-') && pos.len() < 2 {
            pos.push((idx, arg.as_str()));
        }
    }
    match pos.first().map(|&(_, s)| s) {
        Some(
            "test" | "t" | "lint" | "typecheck" | "build" | "audit" | "outdated" | "install" | "i",
        ) => false,
        Some("run") => pos.get(1).is_none_or(|&(_, s)| is_interactive_js_script(s)),
        Some("exec") => pos
            .get(1)
            .is_none_or(|&(i, _)| npx_should_bypass(&args[i..])),
        _ => true,
    }
}

/// Returns true when `yarn` should bypass compaction (allows `test`, `lint`, `typecheck`,
/// `build`, non-dev `run <script>`, `audit`, `outdated`, `install`).
pub(in crate::router) fn yarn_should_bypass(args: &[String]) -> bool {
    let mut sub: Option<&str> = None;
    let mut script: Option<&str> = None;
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "--watch" | "--json"
        ) {
            return true;
        }
        if matches!(arg.as_str(), "--prefix" | "-C" | "--workspace" | "-w") {
            skip_next = true;
            continue;
        }
        if !arg.starts_with('-') {
            if sub.is_none() {
                sub = Some(arg.as_str());
            } else if script.is_none() {
                script = Some(arg.as_str());
            }
        }
    }
    match sub {
        Some("test" | "lint" | "typecheck" | "build" | "audit" | "outdated" | "install") => false,
        Some("run") => script.is_none_or(is_interactive_js_script),
        _ => true,
    }
}

/// Returns true when `vite` should bypass compaction — only `vite build` (non-watch) is allowlisted.
pub(in crate::router) fn vite_should_bypass(args: &[String]) -> bool {
    let mut sub: Option<&str> = None;
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "--watch" | "-w"
        ) {
            return true;
        }
        if matches!(arg.as_str(), "--mode" | "-m" | "--config" | "-c") {
            skip_next = true;
            continue;
        }
        if sub.is_none() && !arg.starts_with('-') {
            sub = Some(arg.as_str());
        }
    }
    sub != Some("build")
}

/// Returns true when `esbuild` should bypass compaction (watch, serve, help, version).
pub(in crate::router) fn esbuild_should_bypass(args: &[String]) -> bool {
    args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "--watch" | "--serve"
        ) || arg.starts_with("--watch=")
            || arg.starts_with("--serve=")
            || arg.starts_with("--servedir=")
    })
}

/// Returns true when `next` should bypass compaction — only `build`, `lint`, `info` are allowlisted.
pub(in crate::router) fn next_should_bypass(args: &[String]) -> bool {
    let mut sub: Option<&str> = None;
    for arg in args {
        if matches!(arg.as_str(), "--help" | "-h" | "--version" | "-v") {
            return true;
        }
        if sub.is_none() && !arg.starts_with('-') {
            sub = Some(arg.as_str());
        }
    }
    !matches!(sub, Some("build" | "lint" | "info"))
}

/// Returns true when `bun` should bypass compaction — allows `test`, non-dev `run <script>`,
/// `build`, `outdated`, `audit`, and `install` (without `--watch` / `--json`).
pub(in crate::router) fn bun_should_bypass(args: &[String]) -> bool {
    let mut subcommand: Option<&str> = None;
    let mut script: Option<&str> = None;
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "--watch" | "--json"
        ) {
            return true;
        }
        if matches!(arg.as_str(), "--cwd" | "--filter") {
            skip_next = true;
            continue;
        }
        if !arg.starts_with('-') {
            if subcommand.is_none() {
                subcommand = Some(arg.as_str());
            } else if script.is_none() {
                script = Some(arg.as_str());
            }
        }
    }
    match subcommand {
        Some("test" | "build" | "outdated" | "audit" | "install" | "i") => false,
        Some("run") => script.is_none_or(is_interactive_js_script),
        _ => true,
    }
}

/// Returns true when `node` should bypass compaction — only non-watch `node --test` is allowlisted.
pub(in crate::router) fn node_should_bypass(args: &[String]) -> bool {
    let mut has_test = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "--watch" | "--watch-path"
        ) || arg.starts_with("--watch-path=")
        {
            return true;
        }
        if arg == "--test" {
            has_test = true;
            continue;
        }
        if arg.starts_with("--test-reporter=tap")
            || arg.starts_with("--test-reporter=junit")
            || arg.starts_with("--test-reporter=lcov")
        {
            return true;
        }
        if arg == "--test-reporter"
            && iter
                .next()
                .is_some_and(|v| matches!(v.as_str(), "tap" | "junit" | "lcov"))
        {
            return true;
        }
        // Stop scanning flags once a script filename is reached (`node my-cli.js --test`).
        if !arg.starts_with('-') {
            break;
        }
    }
    !has_test
}
