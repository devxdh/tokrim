use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::process::{ExitStatus, exit};

use tokrim::init;
use tokrim::router::{self, Pipeline};
use tokrim::runner;
use tokrim::spill::{self, SpillConfig};
use tokrim::transformer::html::HtmlTransformer;
use tokrim::transformer::json::JsonTransformer;
use tokrim::transformer::logs::LogsTransformer;
use tokrim::transformer::markdown::MarkdownTransformer;
use tokrim::transformer::{TransformContext, Transformer};

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.get(1).map(|s| s.as_str()) == Some("init") {
        exit(init::run_init(&argv[2..]));
    }

    let Some((tool, args)) = router::parse_invocation(&argv) else {
        eprintln!("Usage: tkr <gh|curl|init> [args...]");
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
            }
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
