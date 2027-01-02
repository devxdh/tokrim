//! Allowlist predicates for infra, Go lint, cloud read-only JSON, JVM, and C/C++ build tools:
//! `golangci-lint`, `terraform`, `tofu`, `aws`, `gcloud`, `az`, `mvn`, `gradle`, `ctest`,
//! `make`, and `ninja`.

/// Returns true when `golangci-lint` should bypass compaction — only `run` (default text format)
/// without `--out-format`, `--fix`, `--help`, or `--version` is allowlisted.
pub(in crate::router) fn golangci_lint_should_bypass(args: &[String]) -> bool {
    let mut sub: Option<&str> = None;
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "--fix" | "--out-format" | "--output.json.path"
        ) || arg.starts_with("--out-format=")
            || arg.starts_with("--output.")
        {
            return true;
        }
        if matches!(arg.as_str(), "-c" | "--config" | "--timeout") {
            skip_next = true;
            continue;
        }
        if sub.is_none() && !arg.starts_with('-') {
            sub = Some(arg.as_str());
        }
    }
    // `golangci-lint` with no subcommand or `run` is read-only.
    !matches!(sub, None | Some("run"))
}

/// Returns true when `terraform` / `tofu` should bypass compaction — only `plan`, `validate`,
/// `show`, and `output` without `-json`, `-raw`, `-out`, `--help`, or `--version` are allowlisted.
pub(in crate::router) fn terraform_should_bypass(args: &[String]) -> bool {
    let mut sub: Option<&str> = None;
    for arg in args {
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-version" | "-json" | "-raw" | "-out"
        ) || arg.starts_with("-out=")
        {
            return true;
        }
        if sub.is_none() && !arg.starts_with('-') {
            sub = Some(arg.as_str());
        }
    }
    !matches!(sub, Some("plan" | "validate" | "show" | "output"))
}

/// Returns true when `aws` should bypass compaction — only read-only `describe-*`, `list-*`,
/// `get-*`, and `s3 ls` operations without `--query` or non-json `--output` are allowlisted.
pub(in crate::router) fn aws_should_bypass(args: &[String]) -> bool {
    let mut service: Option<&str> = None;
    let mut op: Option<&str> = None;
    let mut skip_next = false;
    let mut output_fmt: Option<&str> = None;

    for (idx, arg) in args.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(arg.as_str(), "--help" | "help" | "--version" | "--query")
            || arg.starts_with("--query=")
        {
            return true;
        }
        if arg == "--output" {
            output_fmt = args.get(idx + 1).map(String::as_str);
            skip_next = true;
            continue;
        }
        if let Some(fmt) = arg.strip_prefix("--output=") {
            output_fmt = Some(fmt);
            continue;
        }
        if arg.starts_with("-o") && arg.len() > 2 {
            output_fmt = Some(&arg[2..]);
            continue;
        }
        if matches!(arg.as_str(), "--profile" | "--region" | "--endpoint-url") {
            skip_next = true;
            continue;
        }
        if !arg.starts_with('-') {
            if service.is_none() {
                service = Some(arg.as_str());
            } else if op.is_none() {
                op = Some(arg.as_str());
            }
        }
    }

    if let Some(fmt) = output_fmt
        && fmt != "json"
    {
        return true;
    }

    let Some(op_name) = op else {
        return true;
    };
    let read_only = op_name.starts_with("describe-")
        || op_name.starts_with("list-")
        || op_name.starts_with("get-")
        || (service == Some("s3") && op_name == "ls");
    !read_only
}

/// Returns true when `gcloud` should bypass compaction — only read-only `list`/`describe`/`get-value`
/// invocations explicitly requesting JSON (`--format=json`) are allowlisted.
pub(in crate::router) fn gcloud_should_bypass(args: &[String]) -> bool {
    let mut has_json = false;
    let mut positionals: Vec<&str> = Vec::new();
    let mut skip_next = false;
    for (idx, arg) in args.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "--filter"
        ) || arg.starts_with("--filter=")
        {
            return true;
        }
        if arg == "--format=json" {
            has_json = true;
            continue;
        } else if arg.starts_with("--format=") {
            return true;
        }
        if arg == "--format" {
            if args.get(idx + 1).map(String::as_str) == Some("json") {
                has_json = true;
                skip_next = true;
                continue;
            }
            return true;
        }
        if matches!(
            arg.as_str(),
            "--project" | "--zone" | "--region" | "--account"
        ) {
            skip_next = true;
            continue;
        }
        if !arg.starts_with('-') {
            positionals.push(arg.as_str());
        }
    }
    // Check that the last command verb (and not an arbitrary flag value or mutating verb) is read-only.
    let has_mutating = positionals.iter().any(|p| {
        matches!(
            *p,
            "delete" | "create" | "update" | "set" | "remove" | "rm" | "cp" | "mv" | "deploy"
        )
    });
    let is_readonly_verb = positionals
        .last()
        .is_some_and(|p| matches!(*p, "list" | "describe" | "get-value"));
    !(has_json && is_readonly_verb && !has_mutating)
}

/// Returns true when `az` should bypass compaction — only read-only `list`/`show` invocations
/// without `--query` or non-json `--output`/`-o` are allowlisted.
pub(in crate::router) fn az_should_bypass(args: &[String]) -> bool {
    let mut positionals: Vec<&str> = Vec::new();
    let mut output_fmt: Option<&str> = None;
    let mut skip_next = false;

    for (idx, arg) in args.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(arg.as_str(), "--help" | "-h" | "--version" | "--query")
            || arg.starts_with("--query=")
        {
            return true;
        }
        if matches!(arg.as_str(), "--output" | "-o") {
            output_fmt = args.get(idx + 1).map(String::as_str);
            skip_next = true;
            continue;
        }
        if let Some(fmt) = arg.strip_prefix("--output=") {
            output_fmt = Some(fmt);
            continue;
        }
        if arg.starts_with("-o") && arg.len() > 2 {
            output_fmt = Some(&arg[2..]);
            continue;
        }
        if matches!(
            arg.as_str(),
            "--name" | "-n" | "--resource-group" | "-g" | "--subscription" | "--ids"
        ) {
            skip_next = true;
            continue;
        }
        if !arg.starts_with('-') {
            positionals.push(arg.as_str());
        }
    }
    if let Some(fmt) = output_fmt
        && fmt != "json"
    {
        return true;
    }
    let has_mutating = positionals.iter().any(|p| {
        matches!(
            *p,
            "delete" | "create" | "update" | "set" | "remove" | "start" | "stop" | "restart"
        )
    });
    let is_readonly_verb = positionals
        .last()
        .is_some_and(|p| matches!(*p, "list" | "show"));
    !is_readonly_verb || has_mutating
}

/// Returns true when `mvn`/`mvnw` should bypass compaction.
pub(in crate::router) fn mvn_should_bypass(args: &[String]) -> bool {
    let mut has_allowed = false;
    for arg in args {
        if matches!(
            arg.as_str(),
            "--help"
                | "-h"
                | "--version"
                | "-v"
                | "-q"
                | "--quiet"
                | "deploy"
                | "release:prepare"
                | "release:perform"
        ) {
            return true;
        }
        if matches!(
            arg.as_str(),
            "test" | "compile" | "test-compile" | "verify" | "package" | "check"
        ) {
            has_allowed = true;
        }
    }
    !has_allowed
}

/// Returns true when `gradle`/`gradlew` should bypass compaction.
pub(in crate::router) fn gradle_should_bypass(args: &[String]) -> bool {
    let mut has_allowed = false;
    for arg in args {
        if matches!(
            arg.as_str(),
            "--help" | "-h" | "--version" | "-v" | "-q" | "--quiet" | "publish" | "uploadArchives"
        ) {
            return true;
        }
        // Strip leading Gradle project path prefix (e.g. `:app:testDebugUnitTest`).
        let task = arg.rsplit(':').next().unwrap_or(arg.as_str());
        if matches!(
            task,
            "test" | "check" | "build" | "compileJava" | "compileKotlin" | "classes"
        ) || task.starts_with("assemble")
            || task.starts_with("compile")
            || task.starts_with("lint")
            || (task.starts_with("test")
                && (task.ends_with("UnitTest")
                    || task.ends_with("Debug")
                    || task.ends_with("Release")))
        {
            has_allowed = true;
        }
    }
    !has_allowed
}

/// Returns true when `ctest`, `make`, or `ninja` should bypass compaction.
pub(in crate::router) fn cpp_build_should_bypass(tool: &str, args: &[String]) -> bool {
    for arg in args {
        if matches!(arg.as_str(), "--help" | "-h" | "--version") {
            return true;
        }
        // On `ctest`, `-V` means `--verbose` (noisy test output, MUST be compacted), not `--version`.
        if tool != "ctest" && matches!(arg.as_str(), "-V" | "-v") {
            return true;
        }
        if tool == "ctest" && matches!(arg.as_str(), "-Q" | "--quiet" | "--show-only" | "-N") {
            return true;
        }
        if tool == "make"
            && matches!(
                arg.as_str(),
                "-s" | "--silent"
                    | "--quiet"
                    | "-n"
                    | "--dry-run"
                    | "--just-print"
                    | "-p"
                    | "--print-data-base"
                    | "install"
                    | "uninstall"
                    | "clean"
                    | "dev"
                    | "serve"
                    | "watch"
                    | "shell"
                    | "menuconfig"
            )
        {
            return true;
        }
        if tool == "ninja"
            && (matches!(arg.as_str(), "-t" | "-n" | "--dry-run" | "install")
                || arg.starts_with("-t"))
        {
            return true;
        }
    }
    false
}
