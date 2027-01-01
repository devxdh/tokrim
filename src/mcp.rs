//! Minimal, zero-dependency stdio JSON-RPC 2.0 MCP server (`tkr mcp`) and
//! capability-based client installer (`tkr mcp init`).
//!
//! Design invariants:
//! - **Strict `stdout` purity:** Only newline-delimited JSON-RPC frames are written to
//!   `stdout`. All diagnostics go to `stderr`, and update checks never run here.
//! - **Zero shell execution:** `run_compact` accepts `tool` + `args[]` and spawns the
//!   allowlisted binary directly with `Command::new` (`Stdio::null()` stdin).
//! - **Bounded resources:** Request lines capped at 1 MB, command stdout/stderr capped
//!   at `MAX_CAPTURE_BYTES`, hard execution timeout (60s default), and `recall_raw`
//!   confined strictly to `spill::resolve_spill_dir()`.

pub mod init;
pub mod tools;

use std::io::{self, BufRead, BufReader, BufWriter, Write};

use serde_json::{Value, json};

/// Hard limit (1 MB) for a single incoming JSON-RPC request line on `stdin`.
const MAX_REQUEST_BYTES: usize = 1024 * 1024;

/// Supported MCP protocol revisions (newest first).
const SUPPORTED_PROTOCOLS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const DEFAULT_PROTOCOL: &str = "2025-03-26";

/// Runs `tkr mcp [init|help]` (defaults to starting the stdio MCP server).
pub fn run_mcp(args: &[String]) -> i32 {
    if let Some(first) = args.first().map(String::as_str) {
        match first {
            "--help" | "-h" | "help" => {
                print_help();
                return 0;
            }
            "init" => return init::run_mcp_init(&args[1..]),
            other => {
                let subs = ["init", "help"];
                if let Some(sug) = crate::ui::did_you_mean(other, &subs) {
                    eprintln!("tkr mcp: unknown subcommand '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!(
                        "tkr mcp: unknown subcommand '{other}' (expected none, `init`, or `--help`)"
                    );
                }
                return 2;
            }
        }
    }

    let stdin = io::stdin();
    let stdout = io::stdout();
    let reader = BufReader::new(stdin.lock());
    let writer = BufWriter::new(stdout.lock());
    match run_stdio_with_io(reader, writer) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("tkr mcp: transport error: {}", e);
            1
        }
    }
}

fn print_help() {
    println!(
        "Usage: tkr mcp [init [OPTIONS]]\n\n\
         Local stdio MCP server exposing 4 read-only tools:\n  \
           run_compact   Run allowlisted CLI tools with compaction (no shell)\n  \
           recall_raw    Read/filter .raw spill files safely inside the spill dir\n  \
           code_outline  Extract symbol outlines or bounded repo maps\n  \
           stats         Read-only token/byte savings summary\n\n\
         Setup split:\n  \
           tkr init       For coding CLIs/IDEs with hooks (Claude Code, Codex, Cursor, OpenCode, Pi, Antigravity)\n  \
           tkr mcp init   For hook-less / GUI clients (Claude Desktop, Zed, Cline, Windsurf)\n\n\
         Subcommands:\n  \
           init          Auto-detect and configure hook-less MCP clients (run `tkr mcp init --help`)\n\n\
         Running `tkr mcp` with no arguments starts the JSON-RPC 2.0 stdio server."
    );
}

/// Runs the MCP JSON-RPC 2.0 loop over arbitrary buffered reader/writer streams.
pub fn run_stdio_with_io<R: BufRead, W: Write>(mut reader: R, mut writer: W) -> io::Result<()> {
    let mut buf = Vec::with_capacity(4096);
    loop {
        match read_bounded_line(&mut reader, &mut buf, MAX_REQUEST_BYTES)? {
            LineRead::Eof => break,
            LineRead::TooLong => {
                let resp = jsonrpc_error(Value::Null, -32600, "request line exceeds 1 MB limit");
                write_frame(&mut writer, &resp)?;
            }
            LineRead::Line => {
                let trimmed = std::str::from_utf8(&buf).map(str::trim);
                match trimmed {
                    Ok("") => continue,
                    Ok(line) => {
                        if let Some(resp) = handle_rpc_line(line) {
                            write_frame(&mut writer, &resp)?;
                        }
                    }
                    Err(_) => {
                        let resp = jsonrpc_error(Value::Null, -32700, "invalid UTF-8 in request");
                        write_frame(&mut writer, &resp)?;
                    }
                }
            }
        }
    }
    writer.flush()
}

enum LineRead {
    Eof,
    Line,
    TooLong,
}

/// Reads a single newline-terminated line into `out`, discarding the remainder of any
/// line longer than `limit` bytes so oversized input cannot exhaust memory.
fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    out: &mut Vec<u8>,
    limit: usize,
) -> io::Result<LineRead> {
    out.clear();
    let mut too_long = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return if too_long {
                Ok(LineRead::TooLong)
            } else if out.is_empty() {
                Ok(LineRead::Eof)
            } else {
                Ok(LineRead::Line)
            };
        }

        if let Some(pos) = memchr::memchr(b'\n', available) {
            let chunk = &available[..pos];
            if !too_long && out.len() + chunk.len() <= limit {
                out.extend_from_slice(chunk);
            } else {
                too_long = true;
            }
            reader.consume(pos + 1);
            return Ok(if too_long {
                LineRead::TooLong
            } else {
                LineRead::Line
            });
        }

        let len = available.len();
        if !too_long && out.len() + len <= limit {
            out.extend_from_slice(available);
        } else {
            too_long = true;
        }
        reader.consume(len);
    }
}

fn write_frame<W: Write>(writer: &mut W, payload: &Value) -> io::Result<()> {
    serde_json::to_writer(&mut *writer, payload)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    writer.write_all(b"\n")?;
    writer.flush()
}

/// Handles a single JSON-RPC 2.0 request line, returning `None` for notifications.
pub fn handle_rpc_line(line: &str) -> Option<Value> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(jsonrpc_error(Value::Null, -32700, "parse error")),
    };

    let Some(obj) = msg.as_object() else {
        return Some(jsonrpc_error(Value::Null, -32600, "invalid request"));
    };

    let id = obj.get("id").cloned();
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(jsonrpc_error(
            id.unwrap_or(Value::Null),
            -32600,
            "jsonrpc must be \"2.0\"",
        ));
    }

    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Some(jsonrpc_error(
            id.unwrap_or(Value::Null),
            -32600,
            "missing method",
        ));
    };

    // Notifications carry no `id` and must never receive a response.
    let req_id = id?;

    let params = obj.get("params");
    match method {
        "initialize" => {
            let client_ver = params
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str);
            let negotiated = client_ver
                .filter(|v| SUPPORTED_PROTOCOLS.contains(v))
                .unwrap_or(DEFAULT_PROTOCOL);
            Some(jsonrpc_result(
                req_id,
                json!({
                    "protocolVersion": negotiated,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "tokrim",
                        "version": env!("CARGO_PKG_VERSION"),
                    }
                }),
            ))
        }
        "ping" => Some(jsonrpc_result(req_id, json!({}))),
        "tools/list" => Some(jsonrpc_result(
            req_id,
            json!({ "tools": tools::tool_definitions() }),
        )),
        "tools/call" => Some(handle_tools_call(req_id, params)),
        _ => Some(jsonrpc_error(
            req_id,
            -32601,
            &format!("method not found: {method}"),
        )),
    }
}

fn handle_tools_call(id: Value, params: Option<&Value>) -> Value {
    let Some(p) = params.and_then(Value::as_object) else {
        return jsonrpc_error(id, -32602, "params must be an object");
    };
    let Some(name) = p.get("name").and_then(Value::as_str) else {
        return jsonrpc_error(id, -32602, "missing tool name");
    };
    let args = match p.get("arguments") {
        None | Some(Value::Null) => serde_json::Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return jsonrpc_error(id, -32602, "arguments must be an object"),
    };

    match tools::dispatch_tool(name, &args) {
        Ok(result) => jsonrpc_result(id, result),
        Err((code, message)) => jsonrpc_error(id, code, &message),
    }
}

fn jsonrpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

fn jsonrpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message,
        },
    })
}
