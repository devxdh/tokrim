//! Non-blocking, cached background update check for `tokrim` (`tkr`).
//!
//! Stores `{"last_checked_unix", "latest_version", "last_notified_unix"}` in
//! `$XDG_STATE_HOME/tokrim/update.json` (fallback `~/.local/state/tokrim/update.json`,
//! or `%LOCALAPPDATA%\tokrim\update.json` on Windows). When the cache is older than
//! 24 hours, spawns a detached `tkr __check-update` child process so wrapped commands
//! incur zero network latency. Notifications print strictly to `stderr`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// Minimum seconds between background GitHub release API checks (24h).
pub const CHECK_INTERVAL_SECS: u64 = 86_400;

/// Minimum seconds between `stderr` update reminders on wrapped commands (24h).
pub const NOTIFY_INTERVAL_SECS: u64 = 86_400;

const RELEASES_LATEST_URL: &str = "https://api.github.com/repos/devxdh/tokrim/releases/latest";

/// Cached update-check state persisted to `update.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateState {
    pub last_checked_unix: u64,
    pub latest_version: Option<String>,
    pub last_notified_unix: u64,
}

/// Returns true when the user or environment opted out of update checks/reminders.
pub fn is_opted_out() -> bool {
    let is_truthy = |name: &str| std::env::var_os(name).is_some_and(|v| v == "true" || v == "1");
    is_truthy("CI") || is_truthy("NO_UPDATE_NOTIFIER") || is_truthy("TOKRIM_NO_UPDATE_CHECK")
}

/// Resolves the cache file path (`$XDG_STATE_HOME/tokrim/update.json` or fallback).
pub fn default_state_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("tokrim").join("update.json");
    }

    #[cfg(windows)]
    {
        if let Some(local_app) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(local_app).join("tokrim").join("update.json");
        }
    }

    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    match home {
        Some(h) => h
            .join(".local")
            .join("state")
            .join("tokrim")
            .join("update.json"),
        None => std::env::temp_dir().join("tokrim-update.json"),
    }
}

/// Parses a `vX.Y.Z` or `X.Y.Z` version string into `(major, minor, patch)`.
/// Pre-release suffixes (e.g. `-rc.1`) are rejected so reminders only target stable releases.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
    if clean.contains('-') {
        return None;
    }
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Returns true when `latest` is strictly newer than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

/// Formats the single-line `stderr` update reminder.
pub fn format_notice(latest: &str, current: &str) -> String {
    let lat = latest.trim().strip_prefix('v').unwrap_or(latest.trim());
    let cur = current.trim().strip_prefix('v').unwrap_or(current.trim());
    format!("[tkr: v{lat} available (current: v{cur}) — run `tkr update`]")
}

/// Reads cached [`UpdateState`] from `path`, returning `None` if absent or malformed.
pub fn read_state(path: &Path) -> Option<UpdateState> {
    let content = fs::read_to_string(path).ok()?;
    let val: Value = serde_json::from_str(&content).ok()?;
    let last_checked_unix = val
        .get("last_checked_unix")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let latest_version = val
        .get("latest_version")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let last_notified_unix = val
        .get("last_notified_unix")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    Some(UpdateState {
        last_checked_unix,
        latest_version,
        last_notified_unix,
    })
}

/// Atomically writes [`UpdateState`] to `path` (`0600` permissions on Unix).
pub fn write_state(path: &Path, state: &UpdateState) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let payload = json!({
        "last_checked_unix": state.last_checked_unix,
        "latest_version": state.latest_version,
        "last_notified_unix": state.last_notified_unix,
    });
    let bytes =
        serde_json::to_vec(&payload).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let tmp_path = path.with_extension(format!("json.tmp.{}", fastrand::u64(..)));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    opts.mode(0o600);
    let mut file = opts.open(&tmp_path)?;
    if let Err(e) = file.write_all(&bytes) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    drop(file);
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

/// Checks cached update state, prints a `stderr` reminder if appropriate, and spawns a
/// detached background refresh if the cache is older than 24 hours.
///
/// When `rate_limited` is `true` (wrapped commands), reminders print at most once per 24 hours.
/// When `rate_limited` is `false` (`tkr stats` / `tkr doctor`), reminders always print when outdated.
pub fn check_and_notify(rate_limited: bool) {
    if is_opted_out() {
        return;
    }
    let path = default_state_path();
    let now = now_unix();
    let current = env!("CARGO_PKG_VERSION");
    let mut state = read_state(&path).unwrap_or_default();

    // Check whether a cached newer release should be announced on stderr.
    if let Some(ref notice) = maybe_build_notice(&state, current, now, rate_limited) {
        eprintln!("{}", notice);
        if rate_limited {
            state.last_notified_unix = now;
            let _ = write_state(&path, &state);
        }
    }

    // Trigger detached background refresh when cache is missing or older than 24 hours.
    if now.saturating_sub(state.last_checked_unix) >= CHECK_INTERVAL_SECS {
        state.last_checked_unix = now;
        let _ = write_state(&path, &state);
        spawn_background_check();
    }
}

/// Pure decision helper returning the `stderr` reminder text when one should be emitted.
pub fn maybe_build_notice(
    state: &UpdateState,
    current: &str,
    now_unix: u64,
    rate_limited: bool,
) -> Option<String> {
    let latest = state.latest_version.as_deref()?;
    if !is_newer_version(current, latest) {
        return None;
    }
    if rate_limited && now_unix.saturating_sub(state.last_notified_unix) < NOTIFY_INTERVAL_SECS {
        return None;
    }
    Some(format_notice(latest, current))
}

/// Internal hidden command (`tkr __check-update`) executed detached in the background.
pub fn run_background_check() -> i32 {
    if is_opted_out() {
        return 0;
    }
    let path = default_state_path();
    let now = now_unix();
    let mut state = read_state(&path).unwrap_or_default();
    state.last_checked_unix = now;

    if let Some(latest) = fetch_latest_release_version() {
        state.latest_version = Some(latest);
        state.last_checked_unix = now;
        let _ = write_state(&path, &state);
    }
    0
}

fn spawn_background_check() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut cmd = Command::new(exe);
    cmd.arg("__check-update")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Detach cleanly so the parent command exits with 0ms waiting.
    let _ = cmd.spawn();
}

fn fetch_latest_release_version() -> Option<String> {
    let curl_bin = crate::runner::find_upstream_binary("curl")?;
    let output = Command::new(curl_bin)
        .args([
            "-fsSL",
            "--max-time",
            "5",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: tokrim-update-check",
            RELEASES_LATEST_URL,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let val: Value = serde_json::from_slice(&output.stdout).ok()?;
    let tag = val.get("tag_name").and_then(Value::as_str)?;
    let normalized = tag.trim().strip_prefix('v').unwrap_or(tag.trim());
    parse_semver(normalized)?;
    Some(normalized.to_string())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
