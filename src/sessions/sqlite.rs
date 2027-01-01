//! Zero-dependency, WAL-safe, read-only SQLite JSON query helper.
//!
//! Prefers the native `sqlite3` CLI (`-readonly -json`) when present, and falls back to
//! `python3`'s stdlib `sqlite3` (`mode=ro` URI, zero external packages). Never writes or
//! takes write locks on live agent databases (`opencode.db`, `conversation_summaries.db`, etc.).
//! Arguments are always passed via argv, never interpolated into shell or Python source.

use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

/// Executes a read-only SQL query against `db_path` and parses the JSON array of row objects.
/// Returns `None` if the database does not exist, neither `sqlite3` nor `python3` is available,
/// or the query fails.
pub(crate) fn query_sqlite_json(db_path: &Path, sql: &str) -> Option<Vec<Value>> {
    if !db_path.is_file() {
        return None;
    }
    if let Some(rows) = query_via_sqlite3_cli(db_path, sql) {
        return Some(rows);
    }
    query_via_python3_stdlib(db_path, sql)
}

/// Escapes a SQL string literal safely (`'` -> `''`) for parameterized-free read-only queries.
pub(crate) fn sql_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        if ch == '\'' {
            out.push_str("''");
        } else if ch == '\0' {
            continue;
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

fn query_via_sqlite3_cli(db_path: &Path, sql: &str) -> Option<Vec<Value>> {
    let out = Command::new("sqlite3")
        .arg("-readonly")
        .arg("-json")
        .arg("-cmd")
        .arg(".timeout 2000")
        .arg(db_path)
        .arg(sql)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    if out.stdout.is_empty() || out.stdout.iter().all(u8::is_ascii_whitespace) {
        return Some(Vec::new());
    }
    serde_json::from_slice::<Vec<Value>>(&out.stdout).ok()
}

fn query_via_python3_stdlib(db_path: &Path, sql: &str) -> Option<Vec<Value>> {
    const SCRIPT: &str = "\
import json, pathlib, sqlite3, sys
db_path, sql = sys.argv[1], sys.argv[2]
uri = pathlib.Path(db_path).resolve().as_uri() + '?mode=ro'
con = sqlite3.connect(uri, uri=True, timeout=2.0)
con.row_factory = sqlite3.Row
def clean(v):
    if isinstance(v, (bytes, bytearray)):
        try:
            return v.decode('utf-8')
        except UnicodeDecodeError:
            return None
    return v
try:
    rows = [{k: clean(r[k]) for k in r.keys()} for r in con.execute(sql).fetchall()]
    sys.stdout.write(json.dumps(rows, ensure_ascii=False))
finally:
    con.close()
";
    let candidates: &[(&str, &[&str])] = if cfg!(windows) {
        &[("python3", &[]), ("python", &[]), ("py", &["-3"])]
    } else {
        &[("python3", &[]), ("python", &[])]
    };
    for &(bin, pre_args) in candidates {
        let Ok(out) = Command::new(bin)
            .args(pre_args)
            .arg("-c")
            .arg(SCRIPT)
            .arg(db_path)
            .arg(sql)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            continue;
        };
        if out.status.success()
            && let Ok(rows) = serde_json::from_slice::<Vec<Value>>(&out.stdout)
        {
            return Some(rows);
        }
    }
    None
}
