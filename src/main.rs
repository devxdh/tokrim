use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::process::{ExitStatus, exit};

use tokrim::completions;
use tokrim::hook;
use tokrim::init;
use tokrim::router::{self, Pipeline, TargetTool};
use tokrim::runner;
use tokrim::spill::{self, SpillConfig};
use tokrim::stats;
use tokrim::transformer::diff::DiffTransformer;
use tokrim::transformer::html::HtmlTransformer;
use tokrim::transformer::json::JsonTransformer;
use tokrim::transformer::list::ListTransformer;
use tokrim::transformer::logs::LogsTransformer;
use tokrim::transformer::markdown::MarkdownTransformer;
use tokrim::transformer::{TransformContext, Transformer};

fn main() {
    let argv: Vec<String> = std::env::args().collect();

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
            "doctor" => exit(init::run_doctor()),
            "hook" => exit(hook::run_hook(&argv[2..])),
            "stats" => exit(stats::run_stats(&argv[2..])),
            "completions" => exit(completions::run_completions(&argv[2..])),
            _ => {}
        }
    }

    let Some((tool, args)) = router::parse_invocation(&argv) else {
        eprintln!("Usage: tkr <gh|curl|wget|init|stats|completions> [args...]");
        exit(2);
    };

    exit(run_proxy(tool, &args));
}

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

    exit_code_from_status(exec.status)
}

fn apply_pipeline(pipeline: Pipeline, tool: &str, args: &[String], raw: Vec<u8>) -> Vec<u8> {
    if pipeline == Pipeline::Passthrough {
        return raw;
    }

    let ctx = TransformContext { tool, args };
    let transformed = match pipeline {
        Pipeline::Markdown => MarkdownTransformer.transform(&raw, &ctx),
        Pipeline::Logs => LogsTransformer.transform(&raw, &ctx),
        Pipeline::Diff => DiffTransformer.transform(&raw, &ctx),
        Pipeline::List => ListTransformer.transform(&raw, &ctx),
        Pipeline::Json(profile) => JsonTransformer { profile }.transform(&raw, &ctx),
        Pipeline::Html => HtmlTransformer.transform(&raw, &ctx),
        Pipeline::Passthrough => unreachable!(),
    };

    let mut cfg = SpillConfig::default();
    if matches!(pipeline, Pipeline::Json(_)) {
        cfg.pointer_on_stdout = false;
    }
    let out_bytes = match spill::maybe_spill(&raw, &transformed.output, tool, &cfg) {
        Ok(outcome) => {
            if !cfg.pointer_on_stdout
                && let Some(ptr) = outcome.pointer
            {
                eprintln!("{}", ptr);
            }
            outcome.output
        }
        Err(_) => transformed.output,
    };

    let _ = stats::record_to_path(&stats::default_stats_path(), raw.len(), out_bytes.len());
    out_bytes
}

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

fn print_help() {
    println!(
        "tkr {} — trim noisy gh, curl, and wget output for AI coding agents\n\n\
         Usage:\n  \
           tkr <gh|curl|wget> [args...]\n  \
           tkr <COMMAND>\n\n\
         Commands:\n  \
           gh           Wrap GitHub CLI (pr/issue/run/api/diff/list)\n  \
           curl         Wrap curl HTTP requests (HTML/JSON)\n  \
           wget         Wrap wget stdout requests (-O- / -qO-)\n  \
           init         Add tkr rules to AI agent global or project configs\n  \
           doctor       Verify upstream binaries and agent configurations\n  \
           stats        Show cumulative bytes and tokens saved\n  \
           completions  Generate shell completion scripts\n\n\
         Options:\n  \
           -h, --help     Print help\n  \
           -V, --version  Print version",
        env!("CARGO_PKG_VERSION")
    );
}
