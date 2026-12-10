use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::process::{ExitStatus, exit};

use tokrim::completions;
use tokrim::init;
use tokrim::router::{self, Pipeline};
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
            "stats" => exit(stats::run_stats(&argv[2..])),
            "completions" => exit(completions::run_completions(&argv[2..])),
            _ => {}
        }
    }

    let Some((tool, args)) = router::parse_invocation(&argv) else {
        eprintln!("Usage: tkr <gh|curl|wget|init|stats|completions> [args...]");
        exit(2);
    };

    let Some(upstream) = runner::find_upstream_binary(tool.as_str()) else {
        eprintln!("tkr: upstream binary '{}' not found in PATH", tool.as_str());
        exit(127);
    };

    if runner::stdout_is_regular_file() || router::should_bypass(tool, &args) {
        match runner::execute_passthrough(&upstream, &args) {
            Ok(status) => exit(exit_code_from_status(status)),
            Err(e) => {
                eprintln!("tkr: failed to execute '{}': {}", upstream.display(), e);
                exit(1);
            }
        }
    }

    let exec = match runner::execute_and_capture(&upstream, &args) {
        Ok(out) => out,
        Err(e) => {
            eprintln!("tkr: failed to execute '{}': {}", upstream.display(), e);
            exit(1);
        }
    };

    if exec.streamed_passthrough {
        exit(exit_code_from_status(exec.status));
    }

    let pipeline = router::select_pipeline(tool, &args, &exec.stdout);
    let ctx = TransformContext {
        tool: tool.as_str(),
        args: &args,
    };

    let final_bytes = match pipeline {
        Pipeline::Passthrough => exec.stdout,
        _ => {
            let transformed = match pipeline {
                Pipeline::Markdown => MarkdownTransformer.transform(&exec.stdout, &ctx),
                Pipeline::Logs => LogsTransformer.transform(&exec.stdout, &ctx),
                Pipeline::Diff => DiffTransformer.transform(&exec.stdout, &ctx),
                Pipeline::List => ListTransformer.transform(&exec.stdout, &ctx),
                Pipeline::Json(profile) => {
                    JsonTransformer { profile }.transform(&exec.stdout, &ctx)
                }
                Pipeline::Html => HtmlTransformer.transform(&exec.stdout, &ctx),
                Pipeline::Passthrough => unreachable!(),
            };

            let mut cfg = SpillConfig::default();
            if matches!(pipeline, Pipeline::Json(_)) {
                cfg.pointer_on_stdout = false;
            }
            let out_bytes =
                match spill::maybe_spill(&exec.stdout, &transformed.output, tool.as_str(), &cfg) {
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

            let _ = stats::record_to_path(
                &stats::default_stats_path(),
                exec.stdout.len(),
                out_bytes.len(),
            );
            out_bytes
        }
    };

    if let Err(e) = io::stdout().write_all(&final_bytes)
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        eprintln!("tkr: failed to write stdout: {}", e);
        exit(1);
    }

    exit(exit_code_from_status(exec.status));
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
           init         Add tkr rules to AI agent global configs\n  \
           stats        Show cumulative bytes and tokens saved\n  \
           completions  Generate shell completion scripts\n\n\
         Options:\n  \
           -h, --help     Print help\n  \
           -V, --version  Print version",
        env!("CARGO_PKG_VERSION")
    );
}
