//! Small terminal UI helpers for user-facing commands (`init`, `doctor`, `stats`,
//! `audit`, `update`, `mcp init`, and `completions`).
//!
//! Never used on agent-facing proxy commands (`gh`, `git`, `cargo`, `pipe`, `hook`,
//! `rewrite`, `mcp` stdio) or `--json` output.

use std::io::{self, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// ANSI color palette gated on terminal detection and `NO_COLOR`.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bold: &'static str,
    pub dim: &'static str,
    pub green: &'static str,
    pub yellow: &'static str,
    pub red: &'static str,
    pub cyan: &'static str,
    pub reset: &'static str,
}

impl Palette {
    /// Returns an active palette when `enabled` is true, or empty strings otherwise.
    pub fn new(enabled: bool) -> Self {
        if enabled {
            Self {
                bold: "\x1b[1m",
                dim: "\x1b[2m",
                green: "\x1b[32m",
                yellow: "\x1b[33m",
                red: "\x1b[31m",
                cyan: "\x1b[36m",
                reset: "\x1b[0m",
            }
        } else {
            Self {
                bold: "",
                dim: "",
                green: "",
                yellow: "",
                red: "",
                cyan: "",
                reset: "",
            }
        }
    }

    /// True when `stdout` is a TTY, `NO_COLOR` is unset, and `no_color` is false.
    pub fn for_stdout(no_color: bool) -> Self {
        let enabled = !no_color
            && io::stdout().is_terminal()
            && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
        Self::new(enabled)
    }

    /// True when `stderr` is a TTY, `NO_COLOR` is unset, and `no_color` is false.
    pub fn for_stderr(no_color: bool) -> Self {
        let enabled = !no_color
            && io::stderr().is_terminal()
            && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
        Self::new(enabled)
    }
}

/// Returns the closest match in `candidates` for a mistyped command or flag.
///
/// Uses Levenshtein edit distance (max 2 edits) so short typos like `audt` or
/// `--hoks` get a helpful suggestion without noisy false matches.
pub fn did_you_mean<'a>(input: &str, candidates: &[&'a str]) -> Option<&'a str> {
    if input.is_empty() || candidates.is_empty() {
        return None;
    }
    let needle = input.to_ascii_lowercase();
    let max_dist = if needle.len() <= 3 { 1 } else { 2 };

    let mut best: Option<(&'a str, usize)> = None;
    for &cand in candidates {
        let d = levenshtein(&needle, &cand.to_ascii_lowercase());
        if d > 0 && d <= max_dist && best.is_none_or(|(_, best_d)| d < best_d) {
            best = Some((cand, d));
        }
    }
    best.map(|(c, _)| c)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b_chars: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    let mut curr = vec![0usize; b_chars.len() + 1];

    for (i, ca) in a.chars().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b_chars.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_chars.len()]
}

/// Lightweight dotted spinner written to `stderr` only when attached to a TTY.
///
/// Calling [`Spinner::stop`] or dropping the spinner stops the background thread
/// and clears the line. When `stderr` is not a TTY or `NO_COLOR` is set, this is a no-op.
pub struct Spinner {
    stop: Arc<AtomicBool>,
    message: Arc<Mutex<String>>,
    handle: Option<JoinHandle<()>>,
}

impl Spinner {
    /// Starts a spinner with `message` if `stderr` is an interactive terminal.
    pub fn start(message: impl Into<String>, enabled: bool) -> Self {
        let active = enabled
            && io::stderr().is_terminal()
            && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
        let stop = Arc::new(AtomicBool::new(false));
        let message = Arc::new(Mutex::new(message.into()));
        if !active {
            return Self {
                stop,
                message,
                handle: None,
            };
        }

        let stop_flag = Arc::clone(&stop);
        let msg_shared = Arc::clone(&message);
        let handle = thread::spawn(move || {
            let mut idx = 0usize;
            while !stop_flag.load(Ordering::Relaxed) {
                let frame = SPINNER_FRAMES[idx % SPINNER_FRAMES.len()];
                let msg = msg_shared.lock().map(|g| g.clone()).unwrap_or_default();
                let _ = write!(io::stderr(), "\r\x1b[2K\x1b[36m{frame}\x1b[0m {msg}");
                let _ = io::stderr().flush();
                idx += 1;
                thread::sleep(Duration::from_millis(80));
            }
            let _ = write!(io::stderr(), "\r\x1b[2K");
            let _ = io::stderr().flush();
        });

        Self {
            stop,
            message,
            handle: Some(handle),
        }
    }

    /// Updates the message shown next to the active spinner.
    pub fn set_message(&self, message: impl Into<String>) {
        if let Ok(mut guard) = self.message.lock() {
            *guard = message.into();
        }
    }

    /// Stops the spinner and clears its line on `stderr`.
    pub fn stop(mut self) {
        self.finish();
    }

    fn finish(&mut self) {
        if let Some(handle) = self.handle.take() {
            self.stop.store(true, Ordering::Relaxed);
            let _ = handle.join();
        }
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.finish();
    }
}
