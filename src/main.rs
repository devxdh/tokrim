//! CLI entrypoint for `tokrim` (`tkr`).
//!
//! `tkr` runs in two modes:
//! - Built-in commands (`init`, `doctor`, `hook`, `pipe`, `stats`, `completions`).
//! - Proxy mode (`tkr gh ...`, `tkr curl ...`, `tkr wget ...`, or symlink/shim invocation),
//!   where `tkr` runs the upstream binary, compacts captured `stdout`, optionally spills raw
//!   bytes to a `.raw` file, records savings, and preserves the upstream exit code.

use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::process::{ExitStatus, exit};

use tokrim::completions;
use tokrim::dedup;
use tokrim::hook;
use tokrim::init;
use tokrim::router::{self, Pipeline, TargetTool};
use tokrim::runner;
use tokrim::spill::{self, SpillConfig};
use tokrim::stats;
use tokrim::transformer::build::BuildTransformer;
use tokrim::transformer::cargo::CargoTransformer;
use tokrim::transformer::describe::DescribeTransformer;
use tokrim::transformer::diff::DiffTransformer;
use tokrim::transformer::fs::FsTransformer;
use tokrim::transformer::git::GitTransformer;
use tokrim::transformer::go::GoTransformer;
use tokrim::transformer::html::HtmlTransformer;
use tokrim::transformer::infra::InfraTransformer;
use tokrim::transformer::jsdiag::JsDiagTransformer;
use tokrim::transformer::json::JsonTransformer;
use tokrim::transformer::jspkg::JsPkgTransformer;
use tokrim::transformer::jstest::JsTestTransformer;
use tokrim::transformer::list::ListTransformer;
use tokrim::transformer::logs::LogsTransformer;
use tokrim::transformer::markdown::MarkdownTransformer;
use tokrim::transformer::pytest::PytestTransformer;
use tokrim::transformer::pytool::PyToolTransformer;
use tokrim::transformer::search::SearchTransformer;
use tokrim::transformer::{TransformContext, Transformer};
use tokrim::update;

fn main() {
    let argv: Vec<String> = std::env::args().collect();

    if let Some((tool, args)) = router::parse_shim_invocation(&argv) {
        exit(run_proxy(tool, &args));
    }

    if let Some(first_arg) = argv.get(1).map(String::as_str) {
        match first_arg {
            "--version" | "-V" => {
                println!("tkr {}", env!("CARGO_PKG_VERSION"));
                exit(0);
            }
            "--help" | "-h" => {
                print_help();
                exit(0);
            }
            "init" => exit(init::run_init(&argv[2..])),
            "doctor" => {
                let doctor_args = &argv[2..];
                let code = init::run_doctor_with_args(doctor_args);
                if !doctor_args
                    .iter()
                    .any(|a| matches!(a.as_str(), "--json" | "--quiet" | "-q" | "--help" | "-h"))
                {
                    update::check_and_notify(false);
                }
                exit(code);
            }
            "hook" => exit(hook::run_hook(&argv[2..])),
            "rewrite" => exit(hook::run_rewrite(&argv[2..])),
            "pipe" => exit(run_pipe(&argv[2..])),
            "stats" => {
                let stats_args = &argv[2..];
                let code = stats::run_stats(stats_args);
                if !stats_args
                    .iter()
                    .any(|a| matches!(a.as_str(), "--json" | "--help" | "-h"))
                {
                    update::check_and_notify(false);
                }
                exit(code);
            }
            "completions" => exit(completions::run_completions(&argv[2..])),
            "update" | "upgrade" => exit(run_update(&argv[2..])),
            "__check-update" => exit(update::run_background_check()),
            _ => {}
        }
    }

    let Some((tool, args)) = router::parse_invocation(&argv) else {
        eprintln!(
            "Usage: tkr <gh|glab|kubectl|docker|git|pytest|cargo|curl|wget|pipe|init|doctor|stats|update|completions> [args...]"
        );
        exit(2);
    };

    exit(run_proxy(tool, &args));
}

/// Reads `stdin` from a pipe (`cmd | tkr pipe`), picks a pipeline from flags or
/// content sniffing, and writes compacted output to `stdout`.
fn run_pipe(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Usage: <cmd> | tkr pipe [--json|--html|--md|--log|--diff|--list]\n\n\
             Reads stdin, auto-detects (or uses explicit flag for) the format, and compacts stdout."
        );
        return 0;
    }

    if std::env::var_os("TOKRIM_BYPASS").is_some_and(|v| v == "1")
        || runner::stdout_is_regular_file()
    {
        let mut stdin = io::stdin().lock();
        let mut stdout = io::stdout().lock();
        if let Err(e) = io::copy(&mut stdin, &mut stdout)
            && e.kind() != io::ErrorKind::BrokenPipe
        {
            eprintln!("tkr pipe: stream error: {}", e);
            return 1;
        }
        return 0;
    }

    let mut raw = Vec::new();
    let mut stdin = io::stdin().lock();
    let mut buf = [0u8; 65_536];
    loop {
        match stdin.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if raw.len() + n > runner::MAX_CAPTURE_BYTES {
                    let mut out = io::stdout().lock();
                    for res in [
                        out.write_all(&raw),
                        out.write_all(&buf[..n]),
                        io::copy(&mut stdin, &mut out).map(|_| ()),
                    ] {
                        if let Err(e) = res {
                            if e.kind() == io::ErrorKind::BrokenPipe {
                                return 0;
                            }
                            eprintln!("tkr pipe: stream error: {}", e);
                            return 1;
                        }
                    }
                    return 0;
                }
                raw.extend_from_slice(&buf[..n]);
            }
            Err(e) => {
                eprintln!("tkr pipe: failed to read stdin: {}", e);
                return 1;
            }
        }
    }

    let pipeline = router::sniff_pipe_pipeline(args, &raw);
    let final_bytes = apply_pipeline(pipeline, "pipe", args, raw);

    if let Err(e) = io::stdout().write_all(&final_bytes)
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        eprintln!("tkr pipe: failed to write stdout: {}", e);
        return 1;
    }
    0
}

/// Wraps an upstream `gh`, `curl`, or `wget` command: passes through when bypassed
/// or redirected to a regular file, and otherwise captures, compacts, and spills `stdout`.
fn run_proxy(tool: TargetTool, args: &[String]) -> i32 {
    let Some(upstream) = runner::find_upstream_binary(tool.as_str()) else {
        eprintln!("tkr: upstream binary '{}' not found in PATH", tool.as_str());
        return 127;
    };

    if runner::stdout_is_regular_file() || router::should_bypass(tool, args) {
        return match runner::execute_passthrough(&upstream, args) {
            Ok(status) => exit_code_from_status(status),
            Err(e) => {
                eprintln!("tkr: failed to execute '{}': {}", upstream.display(), e);
                1
            }
        };
    }

    let dual_pipeline = match tool {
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
            let sub = args
                .iter()
                .find(|a| !a.starts_with('-'))
                .map(String::as_str);
            if sub == Some("test") {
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
    };
    if let Some(pipeline) = dual_pipeline {
        let exec = match runner::execute_and_capture_both(&upstream, args) {
            Ok(out) => out,
            Err(e) => {
                eprintln!("tkr: failed to execute '{}': {}", upstream.display(), e);
                return 1;
            }
        };

        let mut total_raw = 0usize;
        let mut total_out = 0usize;
        let exit_code = exit_code_from_status(exec.status);

        let (out_bytes, out_spilled) = if !exec.stdout_streamed {
            total_raw += exec.stdout.len();
            apply_pipeline_core(pipeline, tool.as_str(), args, exec.stdout)
        } else {
            (Vec::new(), false)
        };
        let (err_bytes, err_spilled) = if !exec.stderr_streamed {
            total_raw += exec.stderr.len();
            apply_pipeline_core(pipeline, tool.as_str(), args, exec.stderr)
        } else {
            (Vec::new(), false)
        };
        let any_spilled = out_spilled || err_spilled;

        let mut dedup_replaced = false;
        if !exec.stdout_streamed
            && !exec.stderr_streamed
            && dedup::is_eligible_pipeline(pipeline)
            && let Some(dcfg) = dedup::DedupConfig::from_env()
        {
            let cwd = std::env::current_dir()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            match dedup::apply_dedup(
                &dcfg,
                &dedup::DedupInput {
                    cwd: &cwd,
                    tool: tool.as_str(),
                    args,
                    exit_code,
                    raw_bytes: total_raw,
                    compacted_stdout: &out_bytes,
                    compacted_stderr: &err_bytes,
                },
            ) {
                dedup::DedupOutcome::Full => {}
                dedup::DedupOutcome::Unchanged { message }
                | dedup::DedupOutcome::Delta { message } => {
                    total_out = message.len();
                    if let Err(e) = io::stdout().write_all(message.as_bytes())
                        && e.kind() != io::ErrorKind::BrokenPipe
                    {
                        eprintln!("tkr: failed to write stdout: {}", e);
                        return 1;
                    }
                    dedup_replaced = true;
                }
            }
        }

        if !dedup_replaced {
            if !exec.stdout_streamed {
                total_out += out_bytes.len();
                if let Err(e) = io::stdout().write_all(&out_bytes)
                    && e.kind() != io::ErrorKind::BrokenPipe
                {
                    eprintln!("tkr: failed to write stdout: {}", e);
                    return 1;
                }
            }
            if !exec.stderr_streamed {
                total_out += err_bytes.len();
                if let Err(e) = io::stderr().write_all(&err_bytes)
                    && e.kind() != io::ErrorKind::BrokenPipe
                {
                    eprintln!("tkr: failed to write stderr: {}", e);
                    return 1;
                }
            }
        }

        if total_raw > 0 || !exec.stdout_streamed || !exec.stderr_streamed {
            let _ = stats::record_run_to_path(
                &stats::default_stats_path(),
                tool.as_str(),
                total_raw,
                total_out,
                any_spilled,
            );
        }

        update::check_and_notify(true);
        return exit_code;
    }

    let exec = match runner::execute_and_capture(&upstream, args) {
        Ok(out) => out,
        Err(e) => {
            eprintln!("tkr: failed to execute '{}': {}", upstream.display(), e);
            return 1;
        }
    };

    if exec.streamed_passthrough {
        return exit_code_from_status(exec.status);
    }

    let pipeline = router::select_pipeline(tool, args, &exec.stdout);
    let final_bytes = apply_pipeline(pipeline, tool.as_str(), args, exec.stdout);

    if let Err(e) = io::stdout().write_all(&final_bytes)
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        eprintln!("tkr: failed to write stdout: {}", e);
        return 1;
    }

    update::check_and_notify(true);
    exit_code_from_status(exec.status)
}

/// Runs the selected [`Transformer`] on `raw`, applies [`spill::maybe_spill`], and
/// records byte savings in `stats.tsv`.
///
/// For `Pipeline::Json(_)`, `cfg.pointer_on_stdout` is set to `false` so `stdout`
/// stays valid JSON and any spill pointer is printed to `stderr`.
fn apply_pipeline(pipeline: Pipeline, tool: &str, args: &[String], raw: Vec<u8>) -> Vec<u8> {
    let raw_len = raw.len();
    let (out_bytes, spilled) = apply_pipeline_core(pipeline, tool, args, raw);
    if pipeline != Pipeline::Passthrough {
        let _ = stats::record_run_to_path(
            &stats::default_stats_path(),
            tool,
            raw_len,
            out_bytes.len(),
            spilled,
        );
    }
    out_bytes
}

fn apply_pipeline_core(
    pipeline: Pipeline,
    tool: &str,
    args: &[String],
    raw: Vec<u8>,
) -> (Vec<u8>, bool) {
    if pipeline == Pipeline::Passthrough {
        return (raw, false);
    }

    let ctx = TransformContext { tool, args };
    let transformed = match pipeline {
        Pipeline::Markdown => MarkdownTransformer.transform(&raw, &ctx),
        Pipeline::Logs => LogsTransformer.transform(&raw, &ctx),
        Pipeline::Describe => DescribeTransformer.transform(&raw, &ctx),
        Pipeline::Diff => DiffTransformer.transform(&raw, &ctx),
        Pipeline::Git => GitTransformer.transform(&raw, &ctx),
        Pipeline::Pytest => PytestTransformer.transform(&raw, &ctx),
        Pipeline::PyTool => PyToolTransformer.transform(&raw, &ctx),
        Pipeline::Cargo => CargoTransformer.transform(&raw, &ctx),
        Pipeline::Go => GoTransformer.transform(&raw, &ctx),
        Pipeline::Infra => InfraTransformer.transform(&raw, &ctx),
        Pipeline::Build => BuildTransformer.transform(&raw, &ctx),
        Pipeline::JsTest => JsTestTransformer.transform(&raw, &ctx),
        Pipeline::JsDiag => JsDiagTransformer.transform(&raw, &ctx),
        Pipeline::JsPkg => JsPkgTransformer.transform(&raw, &ctx),
        Pipeline::List => ListTransformer.transform(&raw, &ctx),
        Pipeline::Search => SearchTransformer.transform(&raw, &ctx),
        Pipeline::Fs => FsTransformer.transform(&raw, &ctx),
        Pipeline::Json(profile) => JsonTransformer { profile }.transform(&raw, &ctx),
        Pipeline::Html => HtmlTransformer.transform(&raw, &ctx),
        Pipeline::Passthrough => unreachable!(),
    };

    let mut cfg = SpillConfig::default();
    if matches!(pipeline, Pipeline::Json(_)) {
        cfg.pointer_on_stdout = false;
        cfg.cap_utf8_on_overflow = false;
    }

    // Never inflate output beyond raw when raw already fits inside the inline budget.
    if transformed.output.len() >= raw.len() && raw.len() <= cfg.max_output_bytes {
        return (raw, false);
    }

    match spill::maybe_spill(&raw, &transformed.output, tool, &cfg) {
        Ok(outcome) => {
            let has_ptr = outcome.pointer.is_some();
            if !cfg.pointer_on_stdout
                && let Some(ptr) = outcome.pointer
            {
                eprintln!("{}", ptr);
            }
            (outcome.output, has_ptr)
        }
        Err(e) => {
            eprintln!("tkr: warning: failed to save raw spill: {}", e);
            let out = if cfg.cap_utf8_on_overflow && transformed.output.len() > cfg.max_output_bytes
            {
                spill::error_focused_cap_utf8(&transformed.output, cfg.max_output_bytes)
            } else {
                transformed.output
            };
            (out, false)
        }
    }
}

/// Converts a process [`ExitStatus`] into a shell exit code (`128 + signal` on Unix).
fn exit_code_from_status(status: ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    if let Some(sig) = status.signal() {
        return 128 + sig;
    }
    1
}

/// Updates `tkr` using the active package manager (`brew`, `cargo`) or official installer.
fn run_update(args: &[String]) -> i32 {
    let mut dry_run = false;
    let mut no_init = false;
    for arg in args {
        match arg.as_str() {
            "--dry-run" | "--check" => dry_run = true,
            "--no-init" => no_init = true,
            "--help" | "-h" => {
                println!(
                    "Usage: tkr update [--dry-run] [--no-init]\n\n\
                     Detects how tkr was installed (Homebrew, Cargo, or installer script),\n\
                     runs the matching upgrade command, and refreshes already-configured\n\
                     tokrim agent rules using the newly installed binary."
                );
                return 0;
            }
            other => {
                eprintln!("tkr update: unknown option '{}'", other);
                return 2;
            }
        }
    }

    let exe = std::env::current_exe().unwrap_or_default();
    let exe_str = exe.to_string_lossy();
    let (label, prog, cmd_args): (&str, &str, Vec<&str>) = if exe_str.contains("Cellar")
        || exe_str.contains("linuxbrew")
        || exe_str.contains("homebrew")
    {
        ("Homebrew", "brew", vec!["upgrade", "devxdh/tap/tkr"])
    } else if exe_str.contains(".cargo") {
        ("Cargo", "cargo", vec!["install", "tokrim", "--locked"])
    } else {
        #[cfg(unix)]
        {
            (
                "install.sh",
                "sh",
                vec![
                    "-c",
                    "curl -fsSL https://raw.githubusercontent.com/devxdh/tokrim/main/install.sh | sh",
                ],
            )
        }
        #[cfg(not(unix))]
        {
            (
                "install.ps1",
                "powershell",
                vec![
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    "irm https://raw.githubusercontent.com/devxdh/tokrim/main/install.ps1 | iex",
                ],
            )
        }
    };

    if dry_run {
        println!(
            "[dry-run] detected {} ({}) -> {} {}",
            label,
            exe.display(),
            prog,
            cmd_args.join(" ")
        );
        if !no_init {
            println!("[dry-run] then run: <new tkr> init --upgrade-existing --yes");
        }
        return 0;
    }

    println!(
        "Updating tkr via {} ({} {})...",
        label,
        prog,
        cmd_args.join(" ")
    );
    let code = match std::process::Command::new(prog).args(&cmd_args).status() {
        Ok(status) => exit_code_from_status(status),
        Err(e) => {
            eprintln!("tkr update: failed to run '{}': {}", prog, e);
            1
        }
    };

    // Invoke the newly installed binary so upgraded rules match the new version.
    if code == 0 && !no_init {
        let new_tkr = runner::find_upstream_binary("tkr").unwrap_or(exe);
        if let Err(e) = std::process::Command::new(&new_tkr)
            .args(["init", "--upgrade-existing", "--yes"])
            .status()
        {
            eprintln!(
                "tkr update: binary upgraded, but failed to refresh rules via '{}': {}",
                new_tkr.display(),
                e
            );
        }
    }
    code
}

/// Prints top-level `tkr --help` usage text.
fn print_help() {
    println!(
        "tkr {} — trim noisy gh, glab, kubectl, docker, git, pytest, cargo, curl, and wget output for AI coding agents\n\n\
         Usage:\n  \
           tkr <gh|glab|kubectl|docker|git|pytest|cargo|curl|wget> [args...]\n  \
           tkr <COMMAND>\n\n\
         Commands:\n  \
           gh           Wrap GitHub CLI (pr/issue/run/workflow/api/diff/list/checks)\n  \
           glab         Wrap GitLab CLI (mr/issue/ci/api/release/repo)\n  \
           kubectl      Wrap Kubernetes CLI (get/describe/logs/events/top/explain/rollout)\n  \
           docker       Wrap Docker CLI (ps/images/logs/inspect/compose/info/stats)\n  \
           git          Wrap Git CLI (diff/show/log/status/branch/stash)\n  \
           pytest       Wrap pytest (collapse passes/warnings, keep all failures/errors)\n  \
           cargo        Wrap cargo (test/build/check/clippy/doc/bench/fmt --check)\n  \
           go           Wrap go (test/build/vet/doc, dual-stream)\n  \
           vitest/jest  Wrap JS/TS test runners & `playwright test` (keep failures)\n  \
           bun/node     Wrap `bun test`, `bunx`, and `node --test` (dual-stream)\n  \
           tsc/eslint   Wrap `tsc`, `eslint`, `oxlint`, `biome`, `prettier`/`oxfmt --check`\n  \
           npm/pnpm     Wrap scripts, `install`, `audit`, `outdated`, `npx`, `yarn`\n  \
           vite/esbuild Wrap `vite build`, `esbuild`, and `next build/lint/info`\n  \
           curl         Wrap curl HTTP requests (HTML/JSON)\n  \
           wget         Wrap wget stdout requests (-O- / -qO-)\n  \
           rg/grep      Wrap ripgrep and grep (file-grouped, caps minified lines)\n  \
           find/ls/tree Wrap find, ls -l, and tree (hides noise dirs, compacts rows)\n  \
           pipe         Auto-compact stdin from scripts (JSON/HTML/Diff/Logs/MD)\n  \
           init         Add tkr rules to AI agent global or project configs\n  \
           doctor       Verify upstream binaries, rtk coexistence, and agent configs\n  \
           update       Update tkr via Homebrew, Cargo, or the official installer\n  \
           stats        Show cumulative bytes and tokens saved\n  \
           completions  Generate shell completion scripts\n\n\
         Options:\n  \
           -h, --help     Print help\n  \
           -V, --version  Print version",
        env!("CARGO_PKG_VERSION")
    );
}
