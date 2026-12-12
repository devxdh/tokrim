use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetTool {
    Gh,
    Curl,
    Wget,
    Unknown,
}

impl TargetTool {
    pub fn as_str(&self) -> &'static str {
        match self {
            TargetTool::Gh => "gh",
            TargetTool::Curl => "curl",
            TargetTool::Wget => "wget",
            TargetTool::Unknown => "unknown",
        }
    }

    fn from_name(name: &str) -> Self {
        match name {
            "gh" => TargetTool::Gh,
            "curl" => TargetTool::Curl,
            "wget" => TargetTool::Wget,
            _ => TargetTool::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonProfile {
    GitHub,
    Generic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pipeline {
    Markdown,
    Logs,
    Diff,
    List,
    Json(JsonProfile),
    Html,
    Passthrough,
}

/// Parses either shim invocation (`gh pr view 1`) or explicit invocation (`tkr gh pr view 1`).
pub fn parse_invocation(argv: &[String]) -> Option<(TargetTool, Vec<String>)> {
    let first = argv.first()?;
    let raw_name = Path::new(first)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(first.as_str());
    let bin_name = raw_name.strip_suffix(".exe").unwrap_or(raw_name);

    match TargetTool::from_name(bin_name) {
        TargetTool::Gh | TargetTool::Curl | TargetTool::Wget => {
            Some((TargetTool::from_name(bin_name), argv[1..].to_vec()))
        }
        TargetTool::Unknown => {
            let second = argv.get(1)?;
            let tool = TargetTool::from_name(second.as_str());
            if tool == TargetTool::Unknown {
                None
            } else {
                Some((tool, argv[2..].to_vec()))
            }
        }
    }
}

/// Returns true when `tkr` should bypass compaction and pass through directly.
/// Uses an allowlist for `gh` subcommands so auth/git/interactive commands are never touched.
pub fn should_bypass(tool: TargetTool, args: &[String]) -> bool {
    if std::env::var_os("TOKRIM_BYPASS").is_some_and(|v| v == "1") {
        return true;
    }

    match tool {
        TargetTool::Gh => {
            for arg in args {
                if matches!(
                    arg.as_str(),
                    "--jq"
                        | "-q"
                        | "--template"
                        | "-t"
                        | "--web"
                        | "-w"
                        | "--help"
                        | "-h"
                        | "--version"
                ) || arg.starts_with("--jq=")
                    || arg.starts_with("--template=")
                {
                    return true;
                }
            }
            !is_gh_allowlisted(args)
        }
        TargetTool::Curl => args.iter().any(|arg| {
            if matches!(
                arg.as_str(),
                "-o" | "--output"
                    | "-O"
                    | "--remote-name"
                    | "-I"
                    | "--head"
                    | "-T"
                    | "--upload-file"
                    | "-w"
                    | "--write-out"
                    | "-h"
                    | "--help"
                    | "-V"
                    | "--version"
            ) || arg.starts_with("--output=")
            {
                return true;
            }
            // Handle bundled short flags like `-sI`, `-sLo`, or `-ofile.html`.
            if arg.starts_with('-') && !arg.starts_with("--") {
                return arg[1..]
                    .chars()
                    .any(|c| matches!(c, 'o' | 'O' | 'I' | 'T' | 'w'));
            }
            false
        }),
        TargetTool::Wget => {
            // Only compact when writing to stdout (`-O-` or `-O -` or `-qO-`);
            // otherwise `wget` writes to a file and stdout is empty/progress.
            let writes_stdout = args.iter().enumerate().any(|(idx, arg)| {
                arg == "-O-"
                    || (arg.starts_with('-') && arg.ends_with("O-"))
                    || ((arg == "-O" || arg == "--output-document")
                        && args.get(idx + 1).is_some_and(|next| next == "-"))
                    || arg == "--output-document=-"
            });
            let has_bypass_flag = args.iter().any(|arg| {
                matches!(
                    arg.as_str(),
                    "--spider" | "-h" | "--help" | "-V" | "--version"
                )
            });
            !writes_stdout || has_bypass_flag
        }
        TargetTool::Unknown => true,
    }
}

fn gh_positional_subcommands(args: &[String]) -> (&str, &str) {
    let mut first = "";
    let mut second = "";
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg.starts_with('-') {
            if matches!(
                arg.as_str(),
                "-R" | "--repo" | "-C" | "--hostname" | "-X" | "--method" | "-F" | "-f" | "-H"
            ) {
                skip_next = true;
            }
            continue;
        }
        if first.is_empty() {
            first = arg.as_str();
        } else {
            second = arg.as_str();
            break;
        }
    }
    (first, second)
}

fn is_gh_allowlisted(args: &[String]) -> bool {
    let (cmd, sub) = gh_positional_subcommands(args);
    matches!(
        (cmd, sub),
        ("api", _)
            | ("pr", "view" | "comment" | "diff" | "list")
            | ("issue", "view" | "comment" | "list")
            | ("run", "view" | "list")
    )
}

/// Picks the transformer pipeline for `(tool, args, payload)`.
pub fn select_pipeline(tool: TargetTool, args: &[String], payload: &[u8]) -> Pipeline {
    if std::str::from_utf8(payload).is_err() {
        return Pipeline::Passthrough;
    }

    match tool {
        TargetTool::Gh => {
            let (cmd, sub) = gh_positional_subcommands(args);
            let has_json_flag = args
                .iter()
                .any(|a| a == "--json" || a.starts_with("--json="));
            if cmd == "api" || has_json_flag {
                return Pipeline::Json(JsonProfile::GitHub);
            }
            if cmd == "pr" && sub == "diff" {
                return Pipeline::Diff;
            }
            if matches!((cmd, sub), ("pr" | "issue" | "run", "list")) {
                return Pipeline::List;
            }
            if cmd == "run" && sub == "view" {
                let has_log = args.iter().any(|a| a == "--log" || a == "--log-failed");
                return if has_log {
                    Pipeline::Logs
                } else {
                    Pipeline::Passthrough
                };
            }
            if matches!(
                (cmd, sub),
                ("pr", "view" | "comment") | ("issue", "view" | "comment")
            ) {
                return Pipeline::Markdown;
            }
            Pipeline::Passthrough
        }
        TargetTool::Curl | TargetTool::Wget => {
            let body = strip_http_headers_if_present(payload);
            let trimmed = trim_ascii_start(body);
            if trimmed.starts_with(b"{") || trimmed.starts_with(b"[") {
                return Pipeline::Json(JsonProfile::Generic);
            }
            if looks_like_html(trimmed) {
                return Pipeline::Html;
            }
            Pipeline::Passthrough
        }
        TargetTool::Unknown => Pipeline::Passthrough,
    }
}

/// Selects a pipeline for `tkr pipe` from explicit flags (`--json`, `--html`, `--md`,
/// `--log`, `--diff`, `--list`) or by auto-sniffing `payload`.
pub fn sniff_pipe_pipeline(args: &[String], payload: &[u8]) -> Pipeline {
    for arg in args {
        match arg.as_str() {
            "--json" => return Pipeline::Json(JsonProfile::Generic),
            "--html" => return Pipeline::Html,
            "--md" | "--markdown" => return Pipeline::Markdown,
            "--log" | "--logs" => return Pipeline::Logs,
            "--diff" => return Pipeline::Diff,
            "--list" => return Pipeline::List,
            _ => {}
        }
    }

    if std::str::from_utf8(payload).is_err() {
        return Pipeline::Passthrough;
    }

    let body = strip_http_headers_if_present(payload);
    let trimmed = trim_ascii_start(body);
    if trimmed.is_empty() {
        return Pipeline::Passthrough;
    }

    if trimmed.starts_with(b"{") || trimmed.starts_with(b"[") {
        return Pipeline::Json(JsonProfile::Generic);
    }

    let sample_len = trimmed.len().min(4096);
    let sample = String::from_utf8_lossy(&trimmed[..sample_len]);

    if sample.starts_with("diff --git ") || sample.contains("\ndiff --git ") {
        return Pipeline::Diff;
    }
    if looks_like_html(trimmed) {
        return Pipeline::Html;
    }
    if sample.contains("\x1b[")
        || sample.contains("\x1b]")
        || sample.contains("##[group]")
        || sample.contains("##[error]")
        || has_rfc3339_timestamp(&sample)
    {
        return Pipeline::Logs;
    }
    if sample.contains("<!--")
        || sample.contains("<details")
        || sample.contains("<svg")
        || sample.contains("data:image/")
        || sample.contains("img.shields.io")
    {
        return Pipeline::Markdown;
    }

    Pipeline::Passthrough
}

fn has_rfc3339_timestamp(sample: &str) -> bool {
    sample.lines().take(5).any(|line| {
        let b = line.as_bytes();
        b.len() >= 20
            && b[4] == b'-'
            && b[7] == b'-'
            && b[10] == b'T'
            && b[13] == b':'
            && b[16] == b':'
            && b[0..4].iter().all(|c| c.is_ascii_digit())
    })
}

fn strip_http_headers_if_present(payload: &[u8]) -> &[u8] {
    if payload.starts_with(b"HTTP/")
        && let Some(pos) = payload.windows(4).position(|w| w == b"\r\n\r\n")
    {
        return &payload[pos + 4..];
    }
    payload
}

fn trim_ascii_start(bytes: &[u8]) -> &[u8] {
    let idx = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    &bytes[idx..]
}

fn looks_like_html(bytes: &[u8]) -> bool {
    let sample_len = bytes.len().min(1024);
    let sample = String::from_utf8_lossy(&bytes[..sample_len]).to_ascii_lowercase();
    sample.contains("<!doctype")
        || sample.contains("<html")
        || sample.contains("<head")
        || sample.contains("<body")
        || sample.contains("<main")
        || sample.contains("<article")
        || sample.contains("<div")
}
