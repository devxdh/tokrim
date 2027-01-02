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

use tokrim::audit;
use tokrim::autopsy;
use tokrim::completions;
use tokrim::dedup;
use tokrim::discover;
use tokrim::filters;
use tokrim::hook;
use tokrim::init;
use tokrim::learn;
use tokrim::mcp;
use tokrim::outline;
use tokrim::pack;
use tokrim::recall;
use tokrim::review;
use tokrim::router::{self, Pipeline, TargetTool};
use tokrim::runner;
use tokrim::sessions;
use tokrim::stats;
use tokrim::transformer;
use tokrim::ui;
use tokrim::undo;
use tokrim::update;
use tokrim::xray;

fn main() {
    let raw_argv: Vec<String> = std::env::args().collect();

    if let Some((tool, args)) = router::parse_shim_invocation(&raw_argv) {
        let shim_name = raw_argv
            .first()
            .and_then(|p| std::path::Path::new(p).file_name())
            .and_then(|s| s.to_str())
            .map(|s| s.strip_suffix(".exe").unwrap_or(s))
            .unwrap_or(tool.as_str());
        exit(run_proxy(tool, shim_name, &args));
    }

    // Peel optional leading cross-platform hook flags (`tkr --hook [--session <id>] <cmd...>`).
    let mut argv = Vec::with_capacity(raw_argv.len());
    if let Some(prog) = raw_argv.first() {
        argv.push(prog.clone());
    }
    let mut arg_idx = 1usize;
    while arg_idx < raw_argv.len() {
        match raw_argv[arg_idx].as_str() {
            "--hook" => {
                runner::set_hook_mode(true);
                arg_idx += 1;
            }
            "--session" => {
                if let Some(sid) = raw_argv.get(arg_idx + 1) {
                    dedup::set_cli_session_id(sid.clone());
                    arg_idx += 2;
                } else {
                    break;
                }
            }
            s if s.starts_with("--session=") => {
                if let Some(sid) = s.strip_prefix("--session=") {
                    dedup::set_cli_session_id(sid.to_string());
                }
                arg_idx += 1;
            }
            "--max-bytes" => {
                if let Some(val) = raw_argv.get(arg_idx + 1)
                    && let Ok(n) = val.parse::<usize>()
                {
                    tokrim::spill::set_cli_max_output_bytes(n);
                    arg_idx += 2;
                } else {
                    break;
                }
            }
            s if s.starts_with("--max-bytes=") => {
                if let Some(val) = s.strip_prefix("--max-bytes=")
                    && let Ok(n) = val.parse::<usize>()
                {
                    tokrim::spill::set_cli_max_output_bytes(n);
                }
                arg_idx += 1;
            }
            _ => break,
        }
    }
    argv.extend_from_slice(&raw_argv[arg_idx..]);

    if argv.len() == 1 {
        print_help();
        exit(0);
    }

    if let Some(first_arg) = argv.get(1).map(String::as_str) {
        match first_arg {
            "--version" | "-V" | "-v" => {
                println!("tkr {}", env!("CARGO_PKG_VERSION"));
                exit(0);
            }
            "--help" | "-h" => {
                print_help();
                exit(0);
            }
            "init" => exit(init::run_init(&argv[2..])),
            "mcp" => exit(mcp::run_mcp(&argv[2..])),
            "audit" => exit(audit::run_audit(&argv[2..])),
            "autopsy" => exit(autopsy::run_autopsy(&argv[2..])),
            "discover" => exit(discover::run_discover(&argv[2..])),
            "learn" => exit(learn::run_learn(&argv[2..])),
            "xray" => exit(xray::run_xray(&argv[2..])),
            "review" => exit(review::run_review(&argv[2..])),
            "session" | "sessions" => exit(sessions::run_session(&argv[2..])),
            "handoff" => exit(sessions::run_handoff(&argv[2..])),
            "outline" => exit(outline::run_outline(&argv[2..])),
            "map" => exit(outline::run_map(&argv[2..])),
            "pack" => exit(pack::run_pack(&argv[2..])),
            "redact" => exit(pack::run_redact(&argv[2..])),
            "filter" => exit(filters::run_filter_cmd(&argv[2..])),
            "trust" => exit(filters::run_trust_cmd(&argv[2..])),
            "undo" => exit(undo::run_undo(&argv[2..])),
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
            "recall" => exit(recall::run_recall(&argv[2..])),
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
            "__complete" => exit(completions::run_complete(&argv[2..])),
            "update" | "upgrade" => exit(run_update(&argv[2..])),
            "__check-update" => exit(update::run_background_check()),
            _ => {}
        }
    }

    let Some((tool, args)) = router::parse_invocation(&argv) else {
        // Fallback 1: `python` / `python3 [-u|-B] -m <pytest|mypy|ruff|unittest>`.
        if let Some(cmd_name) = argv.get(1)
            && let Some((py_mod, mod_args)) = router::python_module_invocation(cmd_name, &argv[2..])
        {
            exit(run_python_module_proxy(
                cmd_name,
                &argv[2..],
                py_mod,
                mod_args,
            ));
        }

        // Fallback 2: dispatch to matching declarative TOML filter (embedded, user, or trusted project).
        if let Some(cmd_name) = argv.get(1)
            && !cmd_name.starts_with('-')
        {
            let cmd_args = &argv[2..];
            let cmd_line = argv[1..].join(" ");
            let cwd = std::env::current_dir().ok();
            let active = filters::load_active_filters(cwd.as_deref());
            if let Some(filter) = active.into_iter().find(|f| f.matches(&cmd_line)) {
                exit(run_filter_proxy(&filter, cmd_name, cmd_args));
            }
        }

        let mut msg =
            "Usage: tkr <command> [args...] (run `tkr --help` for the full list)".to_string();
        if let Some(bad) = argv.get(1)
            && !bad.starts_with('-')
        {
            let mut candidates: Vec<&str> = router::PRIMARY_BINARIES.to_vec();
            candidates.extend_from_slice(&[
                "audit",
                "autopsy",
                "discover",
                "learn",
                "xray",
                "review",
                "session",
                "sessions",
                "handoff",
                "outline",
                "map",
                "pack",
                "redact",
                "filter",
                "trust",
                "undo",
                "pipe",
                "recall",
                "init",
                "mcp",
                "doctor",
                "stats",
                "hook",
                "rewrite",
                "update",
                "upgrade",
                "completions",
            ]);
            if let Some(sug) = ui::did_you_mean(bad, &candidates) {
                msg = format!("tkr: unknown command '{bad}'. Did you mean '{sug}'?\n{msg}");
            } else {
                msg = format!("tkr: unknown command '{bad}'.\n{msg}");
            }
        }
        eprintln!("{msg}");
        exit(2);
    };

    let caller_cmd = argv.get(1).map(String::as_str).unwrap_or(tool.as_str());
    exit(run_proxy(tool, caller_cmd, &args));
}

/// Runs an external command matched by a declarative TOML filter, spilling raw output
/// when trimmed significantly and recording savings in `stats.tsv`.
fn run_filter_proxy(filter: &filters::CompiledFilter, cmd_name: &str, args: &[String]) -> i32 {
    let Some(bin_path) = runner::resolve_upstream_binary(cmd_name) else {
        eprintln!("tkr: '{cmd_name}' not found in PATH");
        return 127;
    };

    let bypass = std::env::var_os("TOKRIM_BYPASS").is_some_and(|v| v == "1")
        || runner::stdout_is_user_redirect()
        || filter.should_bypass_args(args)
        || args
            .iter()
            .any(|a| matches!(a.as_str(), "--help" | "-h" | "--version" | "-V"));
    if bypass {
        return match runner::execute_passthrough(&bin_path, args) {
            Ok(status) => exit_code_from_status(status),
            Err(e) => {
                eprintln!("tkr: failed to run '{cmd_name}': {e}");
                1
            }
        };
    }

    let exec = match runner::execute_and_capture_both(&bin_path, args) {
        Ok(out) => out,
        Err(e) => {
            eprintln!("tkr: failed to run '{cmd_name}': {e}");
            return 1;
        }
    };
    if exec.stdout_streamed && exec.stderr_streamed {
        return exit_code_from_status(exec.status);
    }

    let mut raw = if exec.stdout_streamed {
        Vec::new()
    } else {
        exec.stdout
    };
    let raw_stderr = if exec.stderr_streamed {
        Vec::new()
    } else {
        exec.stderr
    };
    if exec.stdout_streamed {
        if !raw_stderr.is_empty() {
            let err_text = String::from_utf8_lossy(&raw_stderr);
            let err_redacted = tokrim::transformer::redact::redact_secrets(&err_text);
            let _ = io::stderr().write_all(err_redacted.as_bytes());
        }
        return exit_code_from_status(exec.status);
    }
    if !raw_stderr.is_empty() && raw.is_empty() {
        raw = raw_stderr.clone();
    }
    // Never mangle non-UTF-8 binary payloads through regex filters.
    let Ok(raw_str) = std::str::from_utf8(&raw) else {
        let _ = io::stdout().write_all(&raw);
        let _ = io::stderr().write_all(&raw_stderr);
        return exit_code_from_status(exec.status);
    };
    let redacted_raw = tokrim::transformer::redact::redact_secrets(raw_str);
    let filtered = filter.apply_with_exit(&redacted_raw, exec.status.success());
    let candidate = if filtered.len() < redacted_raw.len() {
        let mut b = filtered.into_bytes();
        if !b.is_empty() && !b.ends_with(b"\n") {
            b.push(b'\n');
        }
        b
    } else {
        redacted_raw.as_bytes().to_vec()
    };

    let cfg = tokrim::spill::SpillConfig::default();
    let (final_bytes, spilled) =
        match tokrim::spill::maybe_spill(redacted_raw.as_bytes(), &candidate, cmd_name, &cfg) {
            Ok(outcome) => (outcome.output, outcome.pointer.is_some()),
            Err(_) => (candidate, false),
        };
    let _ = stats::record_run_to_path(
        &stats::default_stats_path(),
        cmd_name,
        raw.len(),
        final_bytes.len(),
        spilled,
    );
    if !exec.stdout_streamed
        && let Err(e) = io::stdout().write_all(&final_bytes)
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        eprintln!("tkr: failed to write stdout: {e}");
        return 1;
    }
    if !exec.stderr_streamed && !raw_stderr.is_empty() && raw_stderr != raw {
        let err_text = String::from_utf8_lossy(&raw_stderr);
        let err_redacted = tokrim::transformer::redact::redact_secrets(&err_text);
        let _ = io::stderr().write_all(err_redacted.as_bytes());
    }
    exit_code_from_status(exec.status)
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
        || runner::stdout_is_user_redirect()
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

/// Preserves any `[tkr: ... | raw: ...]` spill line from `out_bytes`/`err_bytes` when
/// session dedup replaces stdout with an `Unchanged`/`Delta` summary.
fn attach_spill_pointer_if_present(mut msg: String, out_bytes: &[u8], err_bytes: &[u8]) -> String {
    if msg.contains("raw: ") {
        return msg;
    }
    for buf in [out_bytes, err_bytes] {
        let text = String::from_utf8_lossy(buf);
        if let Some(ptr) = text
            .lines()
            .rev()
            .find(|l| l.starts_with("[tkr: ") && l.contains("| raw: "))
        {
            if !msg.ends_with('\n') {
                msg.push('\n');
            }
            msg.push_str(ptr);
            msg.push('\n');
            break;
        }
    }
    msg
}

/// Runs `python`/`python3 [-u|-B] -m <pytest|mypy|ruff|unittest>` while preserving
/// the caller's exact Python interpreter (including explicit virtualenv paths).
fn run_python_module_proxy(
    cmd_name: &str,
    args: &[String],
    py_mod: router::PythonModule,
    mod_args: &[String],
) -> i32 {
    let Some(upstream) = runner::resolve_upstream_binary(cmd_name) else {
        eprintln!("tkr: upstream binary '{cmd_name}' not found");
        return 127;
    };

    if runner::stdout_is_user_redirect()
        || router::python_module_should_bypass(py_mod.module, mod_args)
    {
        return match runner::execute_passthrough(&upstream, args) {
            Ok(status) => exit_code_from_status(status),
            Err(e) => {
                eprintln!("tkr: failed to execute '{}': {}", upstream.display(), e);
                1
            }
        };
    }

    let exec = match runner::execute_and_capture_both(&upstream, args) {
        Ok(out) => out,
        Err(e) => {
            eprintln!("tkr: failed to execute '{}': {}", upstream.display(), e);
            return 1;
        }
    };

    let exit_code = exit_code_from_status(exec.status);
    let mut total_raw = 0usize;
    let mut total_out = 0usize;

    let (out_bytes, out_spilled) = if !exec.stdout_streamed {
        total_raw += exec.stdout.len();
        apply_pipeline_core(py_mod.pipeline, py_mod.module, mod_args, exec.stdout)
    } else {
        (Vec::new(), false)
    };
    let (err_bytes, err_spilled) = if !exec.stderr_streamed {
        total_raw += exec.stderr.len();
        apply_pipeline_core(py_mod.pipeline, py_mod.module, mod_args, exec.stderr)
    } else {
        (Vec::new(), false)
    };
    let any_spilled = out_spilled || err_spilled;

    let mut dedup_replaced = false;
    if !exec.stdout_streamed
        && !exec.stderr_streamed
        && dedup::is_eligible_pipeline(py_mod.pipeline)
        && let Some(dcfg) = dedup::DedupConfig::from_env()
    {
        let cwd = std::env::current_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        match dedup::apply_dedup(
            &dcfg,
            &dedup::DedupInput {
                cwd: &cwd,
                tool: py_mod.module,
                args: mod_args,
                exit_code,
                raw_bytes: total_raw,
                compacted_stdout: &out_bytes,
                compacted_stderr: &err_bytes,
            },
        ) {
            dedup::DedupOutcome::Full => {}
            dedup::DedupOutcome::Unchanged { message } | dedup::DedupOutcome::Delta { message } => {
                let message = attach_spill_pointer_if_present(message, &out_bytes, &err_bytes);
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
            py_mod.module,
            total_raw,
            total_out,
            any_spilled,
        );
    }

    update::check_and_notify(true);
    exit_code
}

/// Wraps an allowlisted upstream command: passes through when bypassed or redirected
/// to a regular file, and otherwise captures, compacts, and spills `stdout` (and `stderr`).
fn run_proxy(tool: TargetTool, raw_cmd: &str, args: &[String]) -> i32 {
    let upstream = if raw_cmd.contains(['/', '\\']) || raw_cmd != tool.as_str() {
        runner::resolve_upstream_binary(raw_cmd)
    } else {
        runner::resolve_upstream_binary(raw_cmd)
            .or_else(|| runner::find_upstream_binary(tool.as_str()))
    };
    let Some(upstream) = upstream else {
        eprintln!("tkr: upstream binary '{}' not found in PATH", raw_cmd);
        return 127;
    };

    if runner::stdout_is_user_redirect() || router::should_bypass(tool, args) {
        return match runner::execute_passthrough(&upstream, args) {
            Ok(status) => exit_code_from_status(status),
            Err(e) => {
                eprintln!("tkr: failed to execute '{}': {}", upstream.display(), e);
                1
            }
        };
    }

    let dual_pipeline = router::dual_stream_pipeline(tool, args);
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

        let (mut out_bytes, out_spilled) = if !exec.stdout_streamed {
            total_raw += exec.stdout.len();
            apply_pipeline_core(pipeline, tool.as_str(), args, exec.stdout)
        } else {
            (Vec::new(), false)
        };
        let (mut err_bytes, err_spilled) = if !exec.stderr_streamed {
            total_raw += exec.stderr.len();
            apply_pipeline_core(pipeline, tool.as_str(), args, exec.stderr)
        } else {
            (Vec::new(), false)
        };
        let any_spilled = out_spilled || err_spilled;

        // Fold bare passing Cargo stderr timing (`ok (0.39s)`) into the passing test summary
        // line on stdout so green `cargo test` runs emit a single clean line.
        if pipeline == Pipeline::Cargo
            && exit_code == 0
            && !exec.stdout_streamed
            && !exec.stderr_streamed
            && let (Ok(out_s), Ok(err_s)) = (
                std::str::from_utf8(&out_bytes),
                std::str::from_utf8(&err_bytes),
            )
            && out_s.starts_with("ok: ")
            && let Some(dur) = err_s
                .trim()
                .strip_prefix("ok (")
                .and_then(|r| r.strip_suffix(')'))
            && !dur.contains('\n')
        {
            let mut merged = String::with_capacity(out_s.len() + dur.len() + 4);
            let mut lines = out_s.split_inclusive('\n');
            if let Some(first) = lines.next() {
                let first_trimmed = first.trim_end_matches(['\r', '\n']);
                merged.push_str(&format!("{first_trimmed} ({dur})\n"));
                for rest in lines {
                    merged.push_str(rest);
                }
                out_bytes = merged.into_bytes();
                err_bytes.clear();
            }
        }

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
                    let final_msg =
                        attach_spill_pointer_if_present(message, &out_bytes, &err_bytes);
                    total_out = final_msg.len();
                    if let Err(e) = io::stdout().write_all(final_msg.as_bytes())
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

/// Runs the selected `Transformer` on `raw`, applies `spill::maybe_spill`, and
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
    let out = transformer::apply_pipeline_with_pointer(pipeline, tool, args, raw);
    if let Some(ptr) = out.stderr_pointer {
        eprintln!("{}", ptr);
    }
    (out.bytes, out.spilled)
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
                    "Usage: tkr update [--dry-run|--check] [--no-init]\n\n\
                     Detects how tkr was installed (Homebrew, Cargo, or installer script),\n\
                     runs the matching upgrade command, and refreshes already-configured\n\
                     tokrim agent rules using the newly installed binary."
                );
                return 0;
            }
            other => {
                let flags = ["--dry-run", "--check", "--no-init", "--help"];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr update: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr update: unknown option '{other}'");
                }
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
            if let Some(shell) = completions::detect_shell()
                && matches!(shell, "bash" | "zsh" | "fish" | "powershell")
            {
                println!("[dry-run] then run: <new tkr> completions --install {shell}");
            }
        }
        return 0;
    }

    let p = ui::Palette::for_stdout(false);
    let pe = ui::Palette::for_stderr(false);
    let old_version = env!("CARGO_PKG_VERSION");
    println!(
        "{}Updating tkr v{} via {}:{} {} {}",
        p.bold,
        old_version,
        label,
        p.reset,
        prog,
        cmd_args.join(" ")
    );
    // Stream the underlying package manager directly so long installs (e.g. Cargo builds)
    // show live progress and keep interactive prompts working.
    let mut update_cmd = std::process::Command::new(prog);
    update_cmd.args(&cmd_args);
    // Preserve custom install dir for script-based installs so updates replace in place.
    if matches!(label, "install.sh" | "install.ps1")
        && let Some(parent) = exe.parent()
        && !parent.as_os_str().is_empty()
    {
        update_cmd.env("TOKRIM_INSTALL_DIR", parent);
    }
    let code = match update_cmd.status() {
        Ok(status) => exit_code_from_status(status),
        Err(e) => {
            eprintln!(
                "{}✗{} tkr update: failed to run '{}': {}",
                pe.red, pe.reset, prog, e
            );
            return 1;
        }
    };

    if code != 0 {
        eprintln!(
            "{}✗{} Failed to update tkr via {label} (exit {code}).",
            pe.red, pe.reset
        );
        return code;
    }

    // On Homebrew, the old versioned Cellar keg may still exist after upgrade; prefer `$PATH`.
    let new_tkr = if label == "Homebrew" {
        runner::find_upstream_binary("tkr").unwrap_or_else(|| exe.clone())
    } else if runner::is_executable(&exe) {
        exe.clone()
    } else {
        runner::find_upstream_binary("tkr").unwrap_or(exe)
    };
    let new_version = std::process::Command::new(&new_tkr)
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().strip_prefix("tkr ").map(str::to_string));

    match new_version.as_deref() {
        Some(v) if v != old_version => {
            println!(
                "{}✓{} Updated tkr via {label}: v{old_version} -> v{v}",
                p.green, p.reset
            );
        }
        Some(v) => {
            println!("{}✓{} tkr is already up to date (v{v}).", p.green, p.reset);
        }
        None => {
            println!("{}✓{} Updated tkr via {label}.", p.green, p.reset);
        }
    }

    // Invoke the newly installed binary so upgraded rules match the new version.
    if !no_init {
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
        // Keep user-level shell completions in sync (never modifies agent configs).
        if let Some(shell) = completions::detect_shell()
            && matches!(shell, "bash" | "zsh" | "fish" | "powershell")
        {
            let _ = std::process::Command::new(&new_tkr)
                .args(["completions", "--install", shell])
                .status();
        }
    }
    code
}

/// Prints top-level `tkr` / `tkr -h` / `tkr --help` usage text, split into
/// human-facing, shared, and AI-agent wrapper commands.
fn print_help() {
    let p = ui::Palette::for_stdout(false);
    let b = p.bold;
    let d = p.dim;
    let c = p.cyan;
    let r = p.reset;
    println!(
        "{b}tkr {ver}{r} {d}- Local DevTools for AI coding{r}\n\n\
         {b}Usage:{r}\n  \
           tkr <command> [options]\n  \
           tkr <tool> [args...]        run a wrapped CLI with compact output\n\n\
         {b}For You (Humans):{r}\n  \
           {c}init{r}         Connect tkr to your AI agents (hooks, rules, Tab completion)\n  \
           {c}review{r}       Check diffs before committing (secrets, deps, tests, API, risks)\n  \
           {c}handoff{r}      Copy a redacted, git-anchored brief to switch agents\n  \
           {c}undo{r}         Restore files from shadow snapshots before agent commands\n  \
           {c}learn{r}        Mine recurring agent mistakes into AGENTS.md rules\n  \
           {c}autopsy{r}      Inspect a session waterfall (terminal, --html, --svg)\n  \
           {c}session{r}      List, resume, or hand off local sessions across 10 agents\n  \
           {c}pack{r}         Bundle code within a token budget (redacts secrets)\n  \
           {c}redact{r}       Scrub secrets and keys from stdin or files\n  \
           {c}xray{r}         See where tokens, truncations, retries, and secrets go\n  \
           {c}stats{r}        Show bytes/tokens saved (+ --card/--svg/--png)\n  \
           {c}audit{r}        Try tkr on your repo with safe read-only commands\n  \
           {c}discover{r}     Replay past session logs to see what tkr would save\n  \
           {c}doctor{r}       Check PATH, hooks, completions, and agent setup\n  \
           {c}completions{r}  Generate or install dynamic Tab completions\n  \
           {c}update{r}       Update tkr and refresh rules & completions\n\n\
         {b}For Both (Humans & AI Agents):{r}\n  \
           {c}outline{r}      List symbols with line numbers for targeted reads\n  \
           {c}map{r}          Print a compact repo symbol map\n  \
           {c}recall{r}       Search or slice saved .raw log files\n  \
           {c}pipe{r}         Compact stdin from scripts (JSON/HTML/Diff/Logs/MD)\n  \
           {c}filter{r}       List or test built-in and project TOML filters\n  \
           {c}trust{r}        Trust or revoke a repo's .tokrim/filters.toml\n  \
           {c}mcp{r}          Run local MCP server or `tkr mcp init` for GUI clients\n\n\
         {b}For AI Agents (CLI wrappers, automatic via hooks):{r}\n  \
           {d}Git & Forge:{r}    gh, glab, git\n  \
           {d}Search & FS:{r}    rg, grep, find, ls, tree\n  \
           {d}Web & APIs:{r}     curl, wget (-O-)\n  \
           {d}Rust/Go/Py:{r}     cargo, go, golangci-lint, pytest, ruff, mypy, pip, pip3, uv\n  \
           {d}JS / TS:{r}        vitest, jest, playwright, bun, bunx, node, tsc, eslint,\n                  \
                            oxlint, biome, prettier, oxfmt, npm, npx, pnpm, yarn, vite, esbuild, next\n  \
           {d}Infra/JVM/C++:{r}  kubectl, docker, terraform, tofu, aws, gcloud, az,\n                  \
                            mvn, gradle, ctest, make, ninja\n  \
           {d}Hooks:{r}          hook, rewrite\n\n\
         {b}Options:{r}\n  \
           --hook              Force hook mode (for non-POSIX shells)\n  \
           --session <id>      Session ID for repeat-run dedup\n  \
           --max-bytes <n>     Inline byte cap (default 16384; TOKRIM_MAX_BYTES wins)\n  \
           -h, --help          Print this help\n  \
           -v, -V, --version   Print version\n\n\
         {b}Quick Start:{r}\n  \
           {d}$ tkr init --hook{r}                    connect tkr to your AI agents\n  \
           {d}$ tkr undo --list{r}                    browse/revert shadow snapshots\n  \
           {d}$ tkr learn .{r}                        check mistakes in this repo\n  \
           {d}$ tkr autopsy -w --html --open{r}       inspect your worst session visually\n  \
           {d}$ tkr review --branch{r}                check your branch before a PR\n  \
           {d}$ tkr handoff --copy{r}                 switch agents without losing context\n  \
           {d}$ tkr pack src --budget 8k --copy{r}    pack code safely for web chat\n  \
           {d}$ tkr xray --days 7{r}                  see where tokens and retries go\n  \
           {d}$ tkr stats{r}                          check savings\n\n\
         {d}Run `tkr <command> --help` for flags and examples.{r}",
        ver = env!("CARGO_PKG_VERSION"),
    );
}
