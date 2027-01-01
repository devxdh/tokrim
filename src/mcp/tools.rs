//! Hardened MCP tool definitions and executors (`run_compact`, `recall_raw`, `stats`).

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::dedup;
use crate::router::{self, Pipeline};
use crate::runner::{self, MAX_CAPTURE_BYTES};
use crate::spill;
use crate::stats;
use crate::transformer;

/// Default execution timeout (seconds) for `run_compact` commands.
pub const DEFAULT_TIMEOUT_SECS: u64 = 60;

/// Maximum lines returned by a single `recall_raw` call.
const MAX_RECALL_LINES: usize = 500;
const DEFAULT_RECALL_LINES: usize = 200;

/// Maximum UTF-8 bytes returned by a single `recall_raw` call.
const MAX_RECALL_BYTES: usize = 20_480;

/// Returns the MCP `tools/list` schema definitions.
/// Descriptions are concise but unambiguous to maximize accuracy without bloat.
pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "run_compact",
            "description": "Run a read-only allowlisted CLI tool (gh, glab, kubectl, docker, git, cargo, go, pytest, ruff, mypy, rg, find, ls, curl, wget, etc.) and return compacted output. Never uses a shell; pass tool and args separately. Rejects mutating, interactive, and streaming flags. Saves full raw output to a .raw file when heavily compacted.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tool": {
                        "type": "string",
                        "description": "CLI executable name, e.g. \"gh\", \"git\", \"cargo\", \"kubectl\", \"curl\"."
                    },
                    "args": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Command arguments without the tool name and without shell syntax."
                    },
                    "cwd": {
                        "type": "string",
                        "description": "Optional working directory for the command."
                    }
                },
                "required": ["tool"],
                "additionalProperties": false
            }
        },
        {
            "name": "recall_raw",
            "description": "Read or substring-filter lines from a .raw spill file produced by run_compact. Strictly confined to tokrim's spill directory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": {
                        "type": "string",
                        "description": "Path or filename of the .raw file from a [tkr: compacted ... | raw: ...] pointer."
                    },
                    "pattern": {
                        "type": "string",
                        "description": "Optional case-insensitive literal substring filter."
                    },
                    "start_line": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "1-indexed starting line number (default 1)."
                    },
                    "max_lines": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 500,
                        "description": "Maximum lines to return (default 200, max 500)."
                    }
                },
                "required": ["file"],
                "additionalProperties": false
            }
        },
        {
            "name": "code_outline",
            "description": "Extract compact symbol declarations with 1-indexed line numbers for a source file (or a bounded directory symbol map) so you can do targeted line-range reads without reading whole files.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "File or directory path to outline or map."
                    },
                    "max_symbols": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 500,
                        "description": "Maximum symbols (for files) or files (for directories) to return."
                    }
                },
                "required": ["path"],
                "additionalProperties": false
            }
        },
        {
            "name": "stats",
            "description": "Return tokrim's read-only byte, token, and .raw spill savings as JSON.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "since": {
                        "type": "string",
                        "description": "Optional window filter (e.g. \"24h\", \"7d\", \"30d\", \"all\")."
                    },
                    "tool": {
                        "type": "string",
                        "description": "Optional single-tool filter (e.g. \"gh\", \"git\", \"cargo\")."
                    },
                    "rate": {
                        "type": "string",
                        "description": "Optional $/1M token rate or preset (e.g. \"sonnet\", \"helium\", \"opus\")."
                    }
                },
                "additionalProperties": false
            }
        }
    ])
}

/// Dispatches an MCP `tools/call` invocation.
/// Returns `Err((jsonrpc_code, message))` for protocol-level errors (unknown tool / bad schema),
/// and `Ok(CallToolResult)` for tool execution outcomes (including `isError: true`).
pub fn dispatch_tool(name: &str, args: &Map<String, Value>) -> Result<Value, (i64, String)> {
    match name {
        "run_compact" => Ok(call_run_compact(args)),
        "recall_raw" => Ok(call_recall_raw(args)),
        "code_outline" => Ok(call_code_outline(args)),
        "stats" => Ok(call_stats(args)),
        other => Err((-32602, format!("unknown tool: {other}"))),
    }
}

fn call_code_outline(args: &Map<String, Value>) -> Value {
    let Some(raw_path) = args.get("path").and_then(Value::as_str) else {
        return tool_text("missing required string parameter `path`".to_string(), true);
    };
    if raw_path.is_empty() || raw_path.contains('\0') {
        return tool_text("invalid `path` parameter".to_string(), true);
    }
    let cap = args
        .get("max_symbols")
        .and_then(Value::as_u64)
        .map(|n| (n as usize).clamp(1, 500));
    let p = Path::new(raw_path);
    if p.is_dir() {
        match crate::outline::render_repo_map(p, 4, cap.unwrap_or(60), 4096, false) {
            Ok(text) => tool_text(text, false),
            Err(e) => tool_text(format!("code_outline failed: {e}"), true),
        }
    } else {
        match crate::outline::outline_file(p, cap.unwrap_or(120)) {
            Ok(o) => tool_text(crate::outline::format_file_outline(&o), false),
            Err(e) => tool_text(format!("code_outline failed: {e}"), true),
        }
    }
}

fn tool_text(text: String, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error,
    })
}

fn call_run_compact(args: &Map<String, Value>) -> Value {
    let Some(tool_name) = args.get("tool").and_then(Value::as_str) else {
        return tool_text("missing required string parameter `tool`".to_string(), true);
    };
    let tool_name = tool_name.trim();
    if tool_name.is_empty() || tool_name.contains('\0') {
        return tool_text("invalid `tool` parameter".to_string(), true);
    }

    let cmd_args: Vec<String> = match args.get("args") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => {
            let mut parsed = Vec::with_capacity(items.len());
            for item in items {
                let Some(s) = item.as_str() else {
                    return tool_text("`args` must be an array of strings".to_string(), true);
                };
                if s.contains('\0') {
                    return tool_text("`args` must not contain NUL bytes".to_string(), true);
                }
                parsed.push(s.to_string());
            }
            parsed
        }
        Some(_) => return tool_text("`args` must be an array of strings".to_string(), true),
    };

    let cwd: Option<PathBuf> = match args.get("cwd") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if !s.is_empty() && !s.contains('\0') => {
            let p = PathBuf::from(s);
            if !p.is_dir() {
                return tool_text(format!("`cwd` is not an existing directory: {s}"), true);
            }
            Some(p)
        }
        Some(_) => return tool_text("invalid `cwd` parameter".to_string(), true),
    };

    let mut argv = Vec::with_capacity(cmd_args.len() + 2);
    argv.push("tkr".to_string());
    argv.push(tool_name.to_string());
    argv.extend(cmd_args.iter().cloned());

    let Some((target, parsed_args)) = router::parse_invocation(&argv) else {
        return tool_text(
            format!(
                "tool '{}' is not supported by tokrim's read-only MCP allowlist",
                tool_name
            ),
            true,
        );
    };

    if router::should_bypass(target, &parsed_args) {
        return tool_text(
            format!(
                "command '{} {}' is rejected (mutating, interactive, streaming, or bypass flag)",
                target.as_str(),
                parsed_args.join(" ")
            ),
            true,
        );
    }

    let Some(upstream) = runner::find_upstream_binary(target.as_str()) else {
        return tool_text(
            format!("upstream binary '{}' not found in PATH", target.as_str()),
            true,
        );
    };

    let timeout = mcp_timeout();
    let captured = match execute_with_timeout(&upstream, &parsed_args, cwd.as_deref(), timeout) {
        Ok(c) => c,
        Err(msg) => return tool_text(msg, true),
    };

    let stdout_truncated = captured.stdout_truncated;
    let stderr_truncated = captured.stderr_truncated;
    let dual_pipeline = router::dual_stream_pipeline(target, &parsed_args);
    let pipeline = dual_pipeline
        .unwrap_or_else(|| router::select_pipeline(target, &parsed_args, &captured.stdout));

    let total_raw = captured.stdout.len()
        + if dual_pipeline.is_some() {
            captured.stderr.len()
        } else {
            0
        };

    let out = transformer::apply_pipeline_with_pointer(
        pipeline,
        target.as_str(),
        &parsed_args,
        captured.stdout,
    );

    let (compacted_stderr, stderr_spilled) =
        if dual_pipeline.is_some() && !captured.stderr.is_empty() {
            let err_out = transformer::apply_pipeline_with_pointer(
                pipeline,
                target.as_str(),
                &parsed_args,
                captured.stderr,
            );
            (err_out.bytes, err_out.spilled)
        } else {
            (captured.stderr, false)
        };

    let any_spilled = out.spilled || stderr_spilled;

    // Session-scoped repeat-run deduplication & line-delta mode for deterministic checks.
    // An MCP server process is naturally a single session, so default to `mcp-<pid>` when
    // no explicit session env var is set (still honoring `TOKRIM_DEDUP=0`).
    let mut dedup_message: Option<String> = None;
    if !stdout_truncated
        && !stderr_truncated
        && dedup::is_eligible_pipeline(pipeline)
        && let Some(dcfg) = dedup::DedupConfig::from_env()
            .or_else(|| dedup::DedupConfig::for_session(format!("mcp-{}", std::process::id())))
    {
        let dedup_cwd = cwd
            .as_deref()
            .map(|p| p.to_string_lossy().into_owned())
            .or_else(|| {
                std::env::current_dir()
                    .ok()
                    .map(|p| p.to_string_lossy().into_owned())
            })
            .unwrap_or_default();
        match dedup::apply_dedup(
            &dcfg,
            &dedup::DedupInput {
                cwd: &dedup_cwd,
                tool: target.as_str(),
                args: &parsed_args,
                exit_code: captured.exit_code,
                raw_bytes: total_raw,
                compacted_stdout: &out.bytes,
                compacted_stderr: &compacted_stderr,
            },
        ) {
            dedup::DedupOutcome::Full => {}
            dedup::DedupOutcome::Unchanged { message } | dedup::DedupOutcome::Delta { message } => {
                dedup_message = Some(message);
            }
        }
    }

    if let Some(msg) = dedup_message {
        if pipeline != Pipeline::Passthrough {
            let _ = stats::record_run_to_path(
                &stats::default_stats_path(),
                target.as_str(),
                total_raw,
                msg.len(),
                any_spilled,
            );
        }
        return json!({
            "content": [{ "type": "text", "text": msg }],
            "isError": !captured.success,
        });
    }

    let total_out = out.bytes.len()
        + if dual_pipeline.is_some() {
            compacted_stderr.len()
        } else {
            0
        };

    if pipeline != Pipeline::Passthrough {
        let _ = stats::record_run_to_path(
            &stats::default_stats_path(),
            target.as_str(),
            total_raw,
            total_out,
            any_spilled,
        );
    }

    let mut primary_text = String::from_utf8_lossy(&out.bytes).into_owned();
    if stdout_truncated {
        primary_text.push_str("\n[tkr mcp: stdout truncated at 32 MB capture limit]");
    }

    let mut content = vec![json!({ "type": "text", "text": primary_text })];

    if let Some(ptr) = out.stderr_pointer {
        content.push(json!({ "type": "text", "text": ptr }));
    }

    if !compacted_stderr.is_empty() {
        let err_budget = 8_192usize;
        let err_bytes = if dual_pipeline.is_none() && compacted_stderr.len() > err_budget {
            spill::error_focused_cap_utf8(&compacted_stderr, err_budget)
        } else {
            compacted_stderr
        };
        let raw_err_text = String::from_utf8_lossy(&err_bytes);
        let mut err_text = transformer::redact::redact_secrets(&raw_err_text).into_owned();
        if stderr_truncated {
            err_text.push_str("\n[tkr mcp: stderr truncated at 32 MB capture limit]");
        }
        content.push(json!({ "type": "text", "text": format!("stderr:\n{err_text}") }));
    }

    json!({
        "content": content,
        "isError": !captured.success,
    })
}

fn mcp_timeout() -> Duration {
    let secs = std::env::var("TOKRIM_MCP_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&s| s > 0)
        .unwrap_or(DEFAULT_TIMEOUT_SECS);
    Duration::from_secs(secs)
}

struct CapturedCommand {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    stdout_truncated: bool,
    stderr_truncated: bool,
    success: bool,
    exit_code: i32,
}

fn read_capped<R: Read>(mut reader: R, limit: usize) -> (Vec<u8>, bool) {
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    let mut truncated = false;
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if !truncated {
                    let remaining = limit.saturating_sub(out.len());
                    if n <= remaining {
                        out.extend_from_slice(&buf[..n]);
                    } else {
                        out.extend_from_slice(&buf[..remaining]);
                        truncated = true;
                    }
                }
            }
            Err(_) => break,
        }
    }
    (out, truncated)
}

/// Executes an upstream binary directly (no shell) with `Stdio::null()` stdin,
/// bounded memory capture, and a hard wall-clock timeout.
fn execute_with_timeout(
    bin: &Path,
    args: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
) -> Result<CapturedCommand, String> {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }

    // Isolate the child in its own process group on Unix so timeout kills grandchildren too
    // (preventing `stdout_handle.join()` from wedging the single-threaded stdio MCP server).
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(|| {
                libc::setpgid(0, 0);
                Ok(())
            });
        }
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to execute '{}': {e}", bin.display()))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let stdout_handle = thread::spawn(move || {
        stdout_pipe.map_or((Vec::new(), false), |p| read_capped(p, MAX_CAPTURE_BYTES))
    });
    let stderr_handle = thread::spawn(move || {
        stderr_pipe.map_or((Vec::new(), false), |p| read_capped(p, MAX_CAPTURE_BYTES))
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    #[cfg(unix)]
                    unsafe {
                        let pgid = child.id() as libc::pid_t;
                        if pgid > 0 {
                            libc::kill(-pgid, libc::SIGKILL);
                        }
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    // Detach reader threads on timeout so an orphan holding pipes cannot deadlock MCP.
                    drop(stdout_handle);
                    drop(stderr_handle);
                    return Err(format!(
                        "command '{}' timed out after {}s",
                        bin.display(),
                        timeout.as_secs()
                    ));
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err(format!("failed waiting on '{}': {e}", bin.display()));
            }
        }
    };

    let (stdout, stdout_truncated) = stdout_handle.join().unwrap_or((Vec::new(), false));
    let (stderr, stderr_truncated) = stderr_handle.join().unwrap_or((Vec::new(), false));

    let exit_code = status
        .code()
        .unwrap_or(if status.success() { 0 } else { 1 });
    Ok(CapturedCommand {
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
        success: status.success(),
        exit_code,
    })
}

fn call_recall_raw(args: &Map<String, Value>) -> Value {
    let Some(file_arg) = args.get("file").and_then(Value::as_str) else {
        return tool_text("missing required string parameter `file`".to_string(), true);
    };
    let file_arg = file_arg.trim();
    if file_arg.is_empty() || file_arg.contains('\0') {
        return tool_text("invalid `file` parameter".to_string(), true);
    }

    let pattern_lower = args
        .get("pattern")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let start_line = match args.get("start_line") {
        None | Some(Value::Null) => 1usize,
        Some(v) => match v.as_u64() {
            Some(n) if n >= 1 => n as usize,
            _ => return tool_text("`start_line` must be an integer >= 1".to_string(), true),
        },
    };

    let max_lines = match args.get("max_lines") {
        None | Some(Value::Null) => DEFAULT_RECALL_LINES,
        Some(v) => match v.as_u64() {
            Some(n) if n >= 1 => (n as usize).min(MAX_RECALL_LINES),
            _ => return tool_text("`max_lines` must be an integer >= 1".to_string(), true),
        },
    };

    let spill_dir = spill::resolve_spill_dir();
    let canon_dir = match fs::canonicalize(&spill_dir) {
        Ok(d) => d,
        Err(_) => {
            return tool_text(
                format!("spill directory does not exist: {}", spill_dir.display()),
                true,
            );
        }
    };

    let requested = {
        let p = Path::new(file_arg);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            spill_dir.join(p)
        }
    };

    let canon_file = match fs::canonicalize(&requested) {
        Ok(p) => p,
        Err(_) => return tool_text(format!("raw spill file not found: {file_arg}"), true),
    };

    if !canon_file.starts_with(&canon_dir) {
        return tool_text(
            "access denied: `file` must reside inside tokrim's spill directory".to_string(),
            true,
        );
    }

    if canon_file.extension().and_then(|e| e.to_str()) != Some("raw") {
        return tool_text(
            "access denied: only `.raw` spill files may be read".to_string(),
            true,
        );
    }

    if !canon_file.is_file() {
        return tool_text(
            "access denied: target is not a regular file".to_string(),
            true,
        );
    }

    let file = match File::open(&canon_file) {
        Ok(f) => f,
        Err(e) => return tool_text(format!("failed to open {}: {e}", file_arg), true),
    };

    let tool_label = canon_file
        .file_stem()
        .and_then(|s| s.to_str())
        .map(crate::recall::parse_spill_tool)
        .unwrap_or("unknown");
    let _ = stats::record_recall_to_path(&stats::default_stats_path(), tool_label);

    let mut out = String::new();
    let mut returned = 0usize;
    let mut truncated = false;
    let mut non_utf8_stop = false;
    let reader = BufReader::new(file);

    for (idx, line_res) in reader.lines().enumerate() {
        let line_no = idx + 1;
        if line_no < start_line {
            continue;
        }
        let line = match line_res {
            Ok(l) => l,
            Err(_) => {
                non_utf8_stop = true;
                out.push_str("[tkr mcp: stopped reading non-UTF-8 content]\n");
                break;
            }
        };

        if let Some(ref pat) = pattern_lower
            && !line.to_ascii_lowercase().contains(pat)
        {
            continue;
        }

        let formatted = format!("{line_no}: {line}\n");
        if out.len() + formatted.len() > MAX_RECALL_BYTES || returned >= max_lines {
            if out.is_empty() && returned < max_lines {
                let budget = MAX_RECALL_BYTES.saturating_sub(96);
                let mut end_b = budget.min(formatted.len());
                while end_b > 0 && !formatted.is_char_boundary(end_b) {
                    end_b -= 1;
                }
                out.push_str(&formatted[..end_b]);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                returned += 1;
            }
            truncated = true;
            break;
        }
        out.push_str(&formatted);
        returned += 1;
    }

    if out.is_empty() && !truncated && !non_utf8_stop {
        return tool_text("(no matching lines)".to_string(), false);
    }
    if truncated {
        out.push_str(&format!(
            "[tkr mcp: truncated after {returned} line(s); pass start_line/pattern to narrow]\n"
        ));
    }

    let redacted = transformer::redact::redact_secrets(&out).into_owned();
    tool_text(redacted, false)
}

fn call_stats(args: &Map<String, Value>) -> Value {
    let since_arg = args.get("since").and_then(Value::as_str);
    let (since_label, cutoff_epoch) = match since_arg {
        Some(raw) => match stats::parse_since(raw) {
            Ok((label, secs)) => {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                (Some(label), secs.map(|d| now.saturating_sub(d)))
            }
            Err(msg) => return tool_text(msg, true),
        },
        None => (None, None),
    };

    let rate = match args.get("rate").and_then(Value::as_str) {
        Some(raw) => match stats::parse_rate(raw) {
            Ok(spec) => spec,
            Err(msg) => return tool_text(msg, true),
        },
        None => stats::RateSpec::default(),
    };

    let tool_filter = args.get("tool").and_then(Value::as_str);
    let path = stats::default_stats_path();
    let mut data = match stats::read_detailed_since_from_path(&path, cutoff_epoch) {
        Ok(d) => d,
        Err(e) => return tool_text(format!("failed to read stats: {e}"), true),
    };

    if let Some(filter) = tool_filter {
        let lower = filter.to_ascii_lowercase();
        data.by_tool
            .retain(|t| t.tool.to_ascii_lowercase() == lower);
        let mut total = stats::StatsSummary::default();
        let mut spills = 0u64;
        for t in &data.by_tool {
            total.runs += t.runs;
            total.raw_bytes += t.raw_bytes;
            total.compacted_bytes += t.compacted_bytes;
            spills += t.spills;
        }
        data.total = total;
        data.total_spills = spills;
        data.legacy_runs = 0;
        data.untimestamped_runs = 0;
    }

    let s = &data.total;
    let saved = s.raw_bytes.saturating_sub(s.compacted_bytes);
    let pct = (saved * 100).checked_div(s.raw_bytes).unwrap_or(0);
    let est_tokens_saved = saved / 4;
    let est_usd = (est_tokens_saved as f64 / 1_000_000.0) * rate.per_m_tokens;

    let tools: Vec<_> = data
        .by_tool
        .iter()
        .map(|t| {
            let ts = t.raw_bytes.saturating_sub(t.compacted_bytes);
            let tp = (ts * 100).checked_div(t.raw_bytes).unwrap_or(0);
            json!({
                "tool": t.tool,
                "runs": t.runs,
                "spills": t.spills,
                "raw_bytes": t.raw_bytes,
                "compacted_bytes": t.compacted_bytes,
                "saved_bytes": ts,
                "saved_pct": tp,
                "est_tokens_saved": ts / 4,
            })
        })
        .collect();

    let payload = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "tool_filter": tool_filter,
        "since": since_label,
        "rate_per_m_tokens": rate.per_m_tokens,
        "rate_label": rate.label,
        "runs": s.runs,
        "spills": data.total_spills,
        "raw_bytes": s.raw_bytes,
        "compacted_bytes": s.compacted_bytes,
        "saved_bytes": saved,
        "saved_pct": pct,
        "est_tokens_saved": est_tokens_saved,
        "est_usd_saved": (est_usd * 10000.0).round() / 10000.0,
        "tools": tools,
    });

    tool_text(
        serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string()),
        false,
    )
}
