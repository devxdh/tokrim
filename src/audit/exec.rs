//! Command execution with timeout and output scoring for `tkr audit`.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::plan::{RepoSignals, build_plan, find_also_available};
use super::{
    AuditEntry, AuditOptions, AuditReport, DEFAULT_TEST_TIMEOUT_SECS, SAMPLE_MAX_CHARS,
    SAMPLE_MAX_LINES, SkippedEntry,
};
use crate::router::{self, Pipeline, TargetTool};
use crate::runner;
use crate::transformer;

pub fn run_audit_with_options(opts: &AuditOptions) -> AuditReport {
    run_audit_with_progress(opts, |_| {})
}

pub(super) fn run_audit_with_progress(opts: &AuditOptions, on_step: impl Fn(&str)) -> AuditReport {
    if let Some(ref file_path) = opts.file {
        return run_file_audit(file_path, opts);
    }
    if let Some(ref custom) = opts.custom_cmd {
        on_step(&custom.join(" "));
        return run_custom_cmd_audit(custom, opts);
    }
    run_audit_in_dir_with_progress(opts, on_step)
}

fn run_file_audit(path: &Path, opts: &AuditOptions) -> AuditReport {
    let start = Instant::now();
    let label = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let mut entries = Vec::new();
    let mut skipped = Vec::new();

    match std::fs::read(path) {
        Ok(mut raw) => {
            if raw.is_empty() {
                skipped.push(SkippedEntry {
                    label,
                    reason: "file is empty".to_string(),
                });
            } else {
                if raw.len() > runner::MAX_CAPTURE_BYTES {
                    raw.truncate(runner::MAX_CAPTURE_BYTES);
                }
                let pipeline = router::sniff_pipe_pipeline(&[], &raw);
                let (compacted, _) = transformer::transform_only(pipeline, "pipe", &[], &raw);
                let kept_note = summarize_kept("pipe", pipeline, &raw, &compacted, 0);
                entries.push(AuditEntry {
                    label,
                    tool: "pipe".to_string(),
                    raw_bytes: raw.len(),
                    compacted_bytes: compacted.len(),
                    exit_code: 0,
                    duration_ms: start.elapsed().as_millis() as u64,
                    kept_note,
                    raw_sample: take_sample(&raw),
                    compacted_sample: take_sample(&compacted),
                });
            }
        }
        Err(e) => {
            skipped.push(SkippedEntry {
                label,
                reason: format!("cannot read file: {e}"),
            });
        }
    }

    AuditReport {
        dir: path.to_path_buf(),
        mode_label: "file replay".to_string(),
        detected: vec!["file".to_string()],
        with_tests: false,
        checks: false,
        online: false,
        may_write_cache_tools: vec![],
        elapsed_ms: start.elapsed().as_millis() as u64,
        rate: opts.rate.clone(),
        entries,
        skipped,
        also_available: vec![],
    }
}

fn run_custom_cmd_audit(custom: &[String], opts: &AuditOptions) -> AuditReport {
    let start = Instant::now();
    let cmd_name = custom[0].as_str();
    let cmd_args = custom[1..].to_vec();
    let label = custom.join(" ");
    let mut entries = Vec::new();
    let mut skipped = Vec::new();

    let Some(bin) = runner::resolve_upstream_binary(cmd_name) else {
        skipped.push(SkippedEntry {
            label,
            reason: "not installed".to_string(),
        });
        return AuditReport {
            dir: opts.dir.clone(),
            mode_label: "single command".to_string(),
            detected: vec![],
            with_tests: false,
            checks: false,
            online: false,
            may_write_cache_tools: vec![],
            elapsed_ms: start.elapsed().as_millis() as u64,
            rate: opts.rate.clone(),
            entries,
            skipped,
            also_available: vec![],
        };
    };

    let tool_opt = match TargetTool::from_name(cmd_name) {
        TargetTool::Unknown => None,
        t => Some(t),
    };
    let timeout_secs = opts.timeout_secs.unwrap_or(DEFAULT_TEST_TIMEOUT_SECS);
    match run_with_timeout(
        &bin,
        &cmd_args,
        &opts.dir,
        &[],
        Duration::from_secs(timeout_secs),
    ) {
        Ok(out) => {
            let include_stderr = !out.stderr.is_empty();
            let raw = combine_streams(out.stdout, out.stderr, include_stderr);
            if raw.is_empty() {
                skipped.push(SkippedEntry {
                    label,
                    reason: format!("no output (exit {})", out.exit_code),
                });
            } else {
                let (pipeline, tool_label) = match tool_opt {
                    Some(t) if router::should_bypass(t, &cmd_args) => {
                        (Pipeline::Passthrough, t.as_str())
                    }
                    Some(t) => (router::select_pipeline(t, &cmd_args, &raw), t.as_str()),
                    None => (router::sniff_pipe_pipeline(&[], &raw), "pipe"),
                };
                let (compacted, _) =
                    transformer::transform_only(pipeline, tool_label, &cmd_args, &raw);
                let kept_note =
                    summarize_kept(tool_label, pipeline, &raw, &compacted, out.exit_code);
                entries.push(AuditEntry {
                    label,
                    tool: tool_label.to_string(),
                    raw_bytes: raw.len(),
                    compacted_bytes: compacted.len(),
                    exit_code: out.exit_code,
                    duration_ms: out.duration_ms,
                    kept_note,
                    raw_sample: take_sample(&raw),
                    compacted_sample: take_sample(&compacted),
                });
            }
        }
        Err(RunError::TimedOut) => {
            skipped.push(SkippedEntry {
                label,
                reason: format!("timed out after {timeout_secs}s"),
            });
        }
        Err(RunError::Io(msg)) => {
            skipped.push(SkippedEntry { label, reason: msg });
        }
    }

    AuditReport {
        dir: opts.dir.clone(),
        mode_label: "single command".to_string(),
        detected: vec![],
        with_tests: false,
        checks: false,
        online: false,
        may_write_cache_tools: vec![],
        elapsed_ms: start.elapsed().as_millis() as u64,
        rate: opts.rate.clone(),
        entries,
        skipped,
        also_available: vec![],
    }
}

/// Runs the directory audit in `opts.dir` and returns the collected report.
pub fn run_audit_in_dir(opts: &AuditOptions) -> AuditReport {
    run_audit_in_dir_with_progress(opts, |_| {})
}

fn run_audit_in_dir_with_progress(opts: &AuditOptions, on_step: impl Fn(&str)) -> AuditReport {
    let start = Instant::now();
    let sig = RepoSignals::detect(&opts.dir);
    let detected = sig.kind_labels();
    let (cmds, mut skipped) = build_plan(&opts.dir, &sig, opts);
    let total_cmds = cmds.len();
    let mut entries = Vec::new();
    let mut seen_tools = BTreeSet::new();
    let mut may_write_cache_tools = Vec::new();

    for (idx, cmd) in cmds.into_iter().enumerate() {
        on_step(&format!("{}/{total_cmds}: {}", idx + 1, cmd.label));
        seen_tools.insert(cmd.tool.as_str().to_string());
        let Some(bin) = runner::find_upstream_binary(cmd.tool.as_str()) else {
            skipped.push(SkippedEntry {
                label: cmd.label,
                reason: "not installed".to_string(),
            });
            continue;
        };

        if cmd.may_write_cache && !may_write_cache_tools.contains(&cmd.tool.as_str().to_string()) {
            may_write_cache_tools.push(cmd.tool.as_str().to_string());
        }

        let timeout_secs = opts.timeout_secs.unwrap_or(cmd.default_timeout_secs);
        match run_with_timeout(
            &bin,
            &cmd.args,
            &opts.dir,
            &cmd.env,
            Duration::from_secs(timeout_secs),
        ) {
            Ok(out) => {
                let raw = combine_streams(out.stdout, out.stderr, cmd.include_stderr);
                if raw.is_empty() {
                    let reason = if cmd.label == "git diff" {
                        "clean working tree".to_string()
                    } else if out.exit_code != 0 {
                        format!("no output (exit {})", out.exit_code)
                    } else {
                        "no output".to_string()
                    };
                    skipped.push(SkippedEntry {
                        label: cmd.label,
                        reason,
                    });
                    continue;
                }

                let pipeline = router::select_pipeline(cmd.tool, &cmd.args, &raw);
                let (compacted, _) =
                    transformer::transform_only(pipeline, cmd.tool.as_str(), &cmd.args, &raw);
                let kept_note =
                    summarize_kept(cmd.tool.as_str(), pipeline, &raw, &compacted, out.exit_code);

                entries.push(AuditEntry {
                    label: cmd.label,
                    tool: cmd.tool.as_str().to_string(),
                    raw_bytes: raw.len(),
                    compacted_bytes: compacted.len(),
                    exit_code: out.exit_code,
                    duration_ms: out.duration_ms,
                    kept_note,
                    raw_sample: take_sample(&raw),
                    compacted_sample: take_sample(&compacted),
                });
            }
            Err(RunError::TimedOut) => {
                skipped.push(SkippedEntry {
                    label: cmd.label,
                    reason: format!("timed out after {timeout_secs}s"),
                });
            }
            Err(RunError::Io(msg)) => {
                skipped.push(SkippedEntry {
                    label: cmd.label,
                    reason: msg,
                });
            }
        }
    }

    for item in &skipped {
        if let Some(first) = item.label.split_whitespace().next() {
            seen_tools.insert(first.to_string());
        }
    }

    let mut mode_parts = vec!["read-only"];
    if opts.checks {
        mode_parts.push("checks");
    }
    if opts.with_tests {
        mode_parts.push("tests");
    }
    if opts.online {
        mode_parts.push("online");
    }
    let mode_label = if mode_parts.len() == 1 {
        "read-only, fast".to_string()
    } else {
        mode_parts.join(" + ")
    };

    AuditReport {
        dir: opts.dir.clone(),
        mode_label,
        detected,
        with_tests: opts.with_tests,
        checks: opts.checks,
        online: opts.online,
        may_write_cache_tools,
        elapsed_ms: start.elapsed().as_millis() as u64,
        rate: opts.rate.clone(),
        entries,
        skipped,
        also_available: find_also_available(&sig, &seen_tools),
    }
}

fn combine_streams(stdout: Vec<u8>, stderr: Vec<u8>, include_stderr: bool) -> Vec<u8> {
    if include_stderr && !stderr.is_empty() {
        if stdout.is_empty() {
            stderr
        } else {
            let mut combined = Vec::with_capacity(stdout.len() + 1 + stderr.len());
            combined.extend_from_slice(&stdout);
            if !combined.ends_with(b"\n") {
                combined.push(b'\n');
            }
            combined.extend_from_slice(&stderr);
            combined
        }
    } else {
        stdout
    }
}

/// Builds a short, plain-English note explaining what `tkr` kept or dropped.
fn summarize_kept(
    tool: &str,
    pipeline: Pipeline,
    raw: &[u8],
    compacted: &[u8],
    exit_code: i32,
) -> String {
    let raw_text = String::from_utf8_lossy(raw);
    let comp_text = String::from_utf8_lossy(compacted);
    let raw_lines = raw_text.lines().count();
    let comp_lines = comp_text.lines().count();

    if tool == "find"
        && let Some(first) = comp_text.lines().next()
        && let Some((_, hidden)) = first.split_once("hidden: ")
    {
        return format!("hid {}", hidden.trim_end_matches(':'));
    }

    if tool == "rg" || tool == "grep" {
        return format!("{raw_lines} raw -> {comp_lines} grouped lines");
    }

    if tool == "git" && pipeline == Pipeline::Git {
        if comp_lines == raw_lines && compacted.len() == raw.len() {
            return "unchanged".to_string();
        }
        return format!("{raw_lines} -> {comp_lines} lines (exit {exit_code})");
    }

    if compacted.len() == raw.len() {
        return format!("kept all ({raw_lines} lines, exit {exit_code})");
    }

    let kind = match pipeline {
        Pipeline::Json(_) => "valid JSON",
        Pipeline::Html => "markdown",
        Pipeline::Diff => "source diff",
        Pipeline::Logs => "logs",
        Pipeline::List => "rows",
        Pipeline::Fs => "entries",
        _ => "lines",
    };
    format!("{raw_lines} -> {comp_lines} {kind} (exit {exit_code})")
}

struct CmdCapture {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    exit_code: i32,
    duration_ms: u64,
}

enum RunError {
    TimedOut,
    Io(String),
}

fn read_capped(mut reader: impl Read) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 16_384];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let remaining = runner::MAX_CAPTURE_BYTES.saturating_sub(buf.len());
                if remaining == 0 {
                    // Drain remaining bytes so the child doesn't block on a full pipe.
                    continue;
                }
                let take = n.min(remaining);
                buf.extend_from_slice(&chunk[..take]);
            }
            Err(_) => break,
        }
    }
    buf
}

fn run_with_timeout(
    bin: &Path,
    args: &[String],
    cwd: &Path,
    env: &[(&str, &str)],
    timeout: Duration,
) -> Result<CmdCapture, RunError> {
    let start = Instant::now();
    let mut command = Command::new(bin);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        command.env(k, v);
    }

    let mut child = command
        .spawn()
        .map_err(|e| RunError::Io(format!("failed to start: {e}")))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_handle = thread::spawn(move || stdout_pipe.map(read_capped).unwrap_or_default());
    let err_handle = thread::spawn(move || stderr_pipe.map(read_capped).unwrap_or_default());

    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(RunError::TimedOut);
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(RunError::Io(format!("wait failed: {e}"))),
        }
    };

    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    let exit_code = status.code().unwrap_or(1);

    Ok(CmdCapture {
        stdout,
        stderr,
        exit_code,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}

fn take_sample(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = Vec::new();
    let mut total = 0usize;
    for line in text.lines() {
        total += 1;
        if lines.len() < SAMPLE_MAX_LINES {
            let trimmed: String = if line.chars().count() > SAMPLE_MAX_CHARS {
                let mut s: String = line.chars().take(SAMPLE_MAX_CHARS).collect();
                s.push('…');
                s
            } else {
                line.to_string()
            };
            lines.push(trimmed);
        }
    }
    if total > SAMPLE_MAX_LINES {
        lines.push(format!("... (+{} more lines)", total - SAMPLE_MAX_LINES));
    }
    lines.join("\n")
}
