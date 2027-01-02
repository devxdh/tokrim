//! Subprocess discovery and `stdout` capture for upstream binaries.
//!
//! Buffered capture modes (`execute_and_capture` and `execute_and_capture_both`) pass
//! `Stdio::null()` for `stdin` so read-only allowlisted commands cannot deadlock waiting
//! on an interactive prompt whose text is trapped inside `tkr`'s output buffer (issue #90).
//! Bypassed commands use `execute_passthrough` with all three streams inherited.

use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::io::AsRawFd;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use std::{env, fs};

/// Hard ceiling (32 MB) for in-memory `stdout` buffering. Above this limit,
/// `tkr` flushes what it buffered and streams the remainder directly to `stdout`
/// so huge accidental binary downloads stay bounded in memory.
pub const MAX_CAPTURE_BYTES: usize = 32 * 1024 * 1024;

/// Default idle duration before buffered partial output is flushed directly to the user
/// and switched to streaming passthrough (override with `TOKRIM_IDLE_FLUSH_SECS`; `0` disables).
pub const DEFAULT_IDLE_FLUSH_SECS: u64 = 10;

/// Resolves the idle-flush timeout from `TOKRIM_IDLE_FLUSH_SECS` (`None` when disabled with `0`).
pub fn idle_flush_timeout() -> Option<Duration> {
    let secs = env::var("TOKRIM_IDLE_FLUSH_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(DEFAULT_IDLE_FLUSH_SECS);
    if secs == 0 {
        None
    } else {
        Some(Duration::from_secs(secs))
    }
}

/// Result of running an upstream binary with `stdout` (and optionally `stderr`) capture.
pub struct ExecutionOutput {
    /// Captured `stdout` bytes (empty when `streamed_passthrough` is true).
    pub stdout: Vec<u8>,
    /// Exit status of the child process.
    pub status: ExitStatus,
    /// True if `stdout` exceeded `MAX_CAPTURE_BYTES` and was streamed directly.
    pub streamed_passthrough: bool,
}

/// Result of running an upstream binary with both `stdout` and `stderr` captured.
pub struct DualExecutionOutput {
    /// Captured `stdout` bytes (empty when `stdout_streamed` is true).
    pub stdout: Vec<u8>,
    /// Captured `stderr` bytes (empty when `stderr_streamed` is true).
    pub stderr: Vec<u8>,
    /// Exit status of the child process.
    pub status: ExitStatus,
    /// True if `stdout` exceeded `MAX_CAPTURE_BYTES` and streamed directly.
    pub stdout_streamed: bool,
    /// True if `stderr` exceeded `MAX_CAPTURE_BYTES` and streamed directly.
    pub stderr_streamed: bool,
}

/// Set to `1` by hooks on every `tkr` call that they write.
pub const HOOK_ENV: &str = "TOKRIM_HOOK";

static HOOK_MODE_OVERRIDE: AtomicBool = AtomicBool::new(false);

/// Enables hook mode for this process (used by the cross-platform `tkr --hook` flag,
/// e.g. on Windows PowerShell where POSIX `TOKRIM_HOOK=1 cmd` syntax is invalid).
pub fn set_hook_mode(enabled: bool) {
    HOOK_MODE_OVERRIDE.store(enabled, Ordering::Relaxed);
}

/// Returns true when this process was invoked by an agent hook (`TOKRIM_HOOK=1` or `--hook`).
pub fn is_hook_mode() -> bool {
    HOOK_MODE_OVERRIDE.load(Ordering::Relaxed)
        || std::env::var_os(HOOK_ENV).is_some_and(|v| v == "1")
}

/// Returns true if the user sent `stdout` to a file (`> out.txt`), whose data must stay unaltered.
///
/// Why: Claude Code captures Bash output in a regular file, so `stdout_is_regular_file` alone cannot
/// tell that capture from a redirect. The hook never rewrites commands with redirects, so a file
/// behind a call marked with [`HOOK_ENV`] (or `--hook`) is always the capture.
pub fn stdout_is_user_redirect() -> bool {
    !is_hook_mode() && stdout_is_regular_file()
}

/// Returns true if standard output is redirected to a regular file (`> out.txt`).
/// When writing to a file, `tkr` bypasses compaction to avoid altering saved data.
#[cfg(unix)]
pub fn stdout_is_regular_file() -> bool {
    let fd = io::stdout().as_raw_fd();
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::fstat(fd, &mut stat) };
    if rc != 0 {
        return false;
    }
    (stat.st_mode & libc::S_IFMT) == libc::S_IFREG
}

#[cfg(windows)]
pub fn stdout_is_regular_file() -> bool {
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const FILE_TYPE_DISK: u32 = 0x0001;
    unsafe extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> isize;
        fn GetFileType(h_file: isize) -> u32;
    }
    let handle = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    if handle == 0 || handle == -1 {
        return false;
    }
    unsafe { GetFileType(handle) == FILE_TYPE_DISK }
}

#[cfg(all(not(unix), not(windows)))]
pub fn stdout_is_regular_file() -> bool {
    false
}

/// Locates an upstream binary by explicit path (when `cmd_name` contains a path separator)
/// or via `$PATH` (avoiding resolving to `tkr` itself), probing `.exe`/`.cmd`/`.bat` on Windows.
pub fn resolve_upstream_binary(cmd_name: &str) -> Option<PathBuf> {
    if cmd_name.contains(['/', '\\']) {
        let p = std::path::Path::new(cmd_name);
        let parent = p.parent().unwrap_or_else(|| std::path::Path::new("."));
        let parent = if parent.as_os_str().is_empty() {
            std::path::Path::new(".")
        } else {
            parent
        };
        let fname = p.file_name()?.to_str()?;
        let cand = resolve_candidate(parent, fname)?;
        if !is_executable(&cand) {
            return None;
        }
        let current_exe = env::current_exe()
            .ok()
            .and_then(|path| fs::canonicalize(path).ok());
        if let (Some(cur), Ok(c)) = (current_exe.as_ref(), fs::canonicalize(&cand))
            && c == *cur
        {
            return None;
        }
        return Some(cand);
    }
    find_upstream_binary(cmd_name)
}

/// Locates the real target binary (e.g. `gh`, `curl`, `wget`) in `$PATH`
/// while avoiding resolving to `tkr` itself.
pub fn find_upstream_binary(target_name: &str) -> Option<PathBuf> {
    let current_exe = env::current_exe()
        .ok()
        .and_then(|path| fs::canonicalize(path).ok());
    let path_var = env::var_os("PATH")?;

    for dir in env::split_paths(&path_var) {
        let candidate = resolve_candidate(&dir, target_name);
        if let Some(cand) = candidate
            && is_executable(&cand)
            && let Ok(canonical_candidate) = fs::canonicalize(&cand)
            && Some(&canonical_candidate) != current_exe.as_ref()
        {
            return Some(cand);
        }
    }
    None
}

/// Checks whether `dir/target_name` (preferring `.exe`/`.cmd`/`.bat` on Windows) exists as a regular file.
fn resolve_candidate(dir: &std::path::Path, target_name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let lower = target_name.to_ascii_lowercase();
        if !lower.ends_with(".exe") && !lower.ends_with(".cmd") && !lower.ends_with(".bat") {
            for ext in ["exe", "cmd", "bat"] {
                let candidate = dir.join(format!("{}.{}", target_name, ext));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    let direct = dir.join(target_name);
    if direct.is_file() {
        return Some(direct);
    }
    None
}

/// Checks that `path` is a regular file executable by the current user on Unix.
#[cfg(unix)]
pub fn is_executable(path: &std::path::Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    if let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) {
        return unsafe { libc::access(c_path.as_ptr(), libc::X_OK) } == 0;
    }
    (meta.permissions().mode() & 0o111) != 0
}

#[cfg(not(unix))]
pub fn is_executable(path: &std::path::Path) -> bool {
    path.is_file()
}

/// Spawns the underlying binary with `stdin` set to null (preventing hidden-prompt
/// deadlocks while buffering) and `stderr` inherited, capturing `stdout` up to `MAX_CAPTURE_BYTES`.
pub fn execute_and_capture(binary_path: &PathBuf, args: &[String]) -> io::Result<ExecutionOutput> {
    let mut child = Command::new(binary_path)
        .args(args)
        .env_remove(HOOK_ENV)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;

    let read_res = match child.stdout.take() {
        Some(out_pipe) => read_pipe_bounded(out_pipe, false),
        None => Ok((Vec::new(), false)),
    };

    // Always reap the child even if reading/flushing stdout failed.
    let status = child.wait()?;
    let (stdout, streamed_passthrough) = read_res?;
    Ok(ExecutionOutput {
        stdout,
        status,
        streamed_passthrough,
    })
}

/// Flushes `buffered` and `chunk` to `out`, then copies the rest of `pipe` directly.
fn write_streaming_fallback(
    out: &mut impl Write,
    buffered: &[u8],
    chunk: &[u8],
    pipe: &mut impl Read,
) -> io::Result<()> {
    out.write_all(buffered)?;
    out.write_all(chunk)?;
    io::copy(pipe, out)?;
    Ok(())
}

/// Reads a child pipe up to `MAX_CAPTURE_BYTES`, switching to direct streaming if either
/// the byte ceiling is exceeded OR the child emits partial output and then sits idle for
/// [`idle_flush_timeout`] (preventing stalled prompts/logs from appearing as an empty log).
fn read_pipe_bounded<R: Read + Send + 'static>(
    pipe: R,
    is_stderr: bool,
) -> io::Result<(Vec<u8>, bool)> {
    read_pipe_bounded_with_timeout(pipe, is_stderr, idle_flush_timeout())
}

/// Same as `read_pipe_bounded`, with an explicit idle-flush timeout (useful for tests).
pub fn read_pipe_bounded_with_timeout<R: Read + Send + 'static>(
    mut pipe: R,
    is_stderr: bool,
    timeout: Option<Duration>,
) -> io::Result<(Vec<u8>, bool)> {
    let Some(idle_timeout) = timeout else {
        return read_pipe_bounded_blocking(pipe, is_stderr);
    };

    enum Chunk {
        Data(Vec<u8>),
        Eof,
        Err(io::Error),
    }

    let (tx, rx) = mpsc::sync_channel(8);
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 65_536];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) => {
                    let _ = tx.send(Chunk::Eof);
                    break;
                }
                Ok(n) => {
                    if tx.send(Chunk::Data(buf[..n].to_vec())).is_err() {
                        break;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Chunk::Err(e));
                    break;
                }
            }
        }
    });

    let mut captured = Vec::new();
    let mut streaming = false;

    let result: io::Result<(Vec<u8>, bool)> = loop {
        match rx.recv_timeout(idle_timeout) {
            Ok(Chunk::Data(chunk)) => {
                if streaming {
                    if let Err(e) = write_raw_chunk(is_stderr, &chunk) {
                        if e.kind() == io::ErrorKind::BrokenPipe {
                            break Ok((Vec::new(), true));
                        }
                        break Err(e);
                    }
                    continue;
                }
                if captured.len() + chunk.len() > MAX_CAPTURE_BYTES {
                    if let Err(e) = write_raw_buffered(is_stderr, &captured, &chunk) {
                        if e.kind() == io::ErrorKind::BrokenPipe {
                            break Ok((Vec::new(), true));
                        }
                        break Err(e);
                    }
                    captured.clear();
                    streaming = true;
                    continue;
                }
                captured.extend_from_slice(&chunk);
            }
            Ok(Chunk::Eof) | Err(RecvTimeoutError::Disconnected) => {
                break if streaming {
                    Ok((Vec::new(), true))
                } else {
                    Ok((captured, false))
                };
            }
            Ok(Chunk::Err(e)) => {
                break Err(e);
            }
            Err(RecvTimeoutError::Timeout) => {
                // Only flush & stream when partial output has already arrived and stalled.
                if !streaming && !captured.is_empty() {
                    if let Err(e) = write_raw_buffered(is_stderr, &captured, &[]) {
                        if e.kind() == io::ErrorKind::BrokenPipe {
                            break Ok((Vec::new(), true));
                        }
                        break Err(e);
                    }
                    captured.clear();
                    streaming = true;
                }
            }
        }
    };

    // Drop `rx` before joining so an early break (e.g. BrokenPipe) unblocks `tx.send(...)`.
    drop(rx);
    let _ = reader.join();
    result
}

fn write_raw_chunk(is_stderr: bool, chunk: &[u8]) -> io::Result<()> {
    if is_stderr {
        let mut err = io::stderr().lock();
        err.write_all(chunk)?;
        err.flush()
    } else {
        let mut out = io::stdout().lock();
        out.write_all(chunk)?;
        out.flush()
    }
}

fn write_raw_buffered(is_stderr: bool, buffered: &[u8], chunk: &[u8]) -> io::Result<()> {
    if is_stderr {
        let mut err = io::stderr().lock();
        err.write_all(buffered)?;
        err.write_all(chunk)?;
        err.flush()
    } else {
        let mut out = io::stdout().lock();
        out.write_all(buffered)?;
        out.write_all(chunk)?;
        out.flush()
    }
}

/// Reads a child pipe up to `MAX_CAPTURE_BYTES` without an idle-flush timer.
fn read_pipe_bounded_blocking(mut pipe: impl Read, is_stderr: bool) -> io::Result<(Vec<u8>, bool)> {
    let mut captured = Vec::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = pipe.read(&mut buf)?;
        if n == 0 {
            break;
        }
        if captured.len() + n > MAX_CAPTURE_BYTES {
            let write_res = if is_stderr {
                let mut err = io::stderr().lock();
                write_streaming_fallback(&mut err, &captured, &buf[..n], &mut pipe)
            } else {
                let mut out = io::stdout().lock();
                write_streaming_fallback(&mut out, &captured, &buf[..n], &mut pipe)
            };
            if let Err(e) = write_res
                && e.kind() != io::ErrorKind::BrokenPipe
            {
                return Err(e);
            }
            captured.clear();
            return Ok((captured, true));
        }
        captured.extend_from_slice(&buf[..n]);
    }
    Ok((captured, false))
}

/// Spawns the underlying binary capturing both `stdout` and `stderr` in parallel
/// (preventing pipe deadlocks on compilers like `cargo`) with `stdin` set to null
/// so interactive prompts fail fast instead of hanging behind buffered pipes.
pub fn execute_and_capture_both(
    binary_path: &PathBuf,
    args: &[String],
) -> io::Result<DualExecutionOutput> {
    let mut child = Command::new(binary_path)
        .args(args)
        .env_remove(HOOK_ENV)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let err_pipe = child.stderr.take();
    let err_handle = std::thread::spawn(move || -> io::Result<(Vec<u8>, bool)> {
        match err_pipe {
            Some(pipe) => read_pipe_bounded(pipe, true),
            None => Ok((Vec::new(), false)),
        }
    });

    let stdout_res = match child.stdout.take() {
        Some(pipe) => read_pipe_bounded(pipe, false),
        None => Ok((Vec::new(), false)),
    };

    // Always join the stderr reader thread and reap the child even on read error.
    let stderr_res = err_handle
        .join()
        .map_err(|_| io::Error::other("stderr reader thread panicked"))?;
    let status = child.wait()?;
    let (stdout, stdout_streamed) = stdout_res?;
    let (stderr, stderr_streamed) = stderr_res?;

    Ok(DualExecutionOutput {
        stdout,
        stderr,
        status,
        stdout_streamed,
        stderr_streamed,
    })
}

/// Executes the underlying binary with all streams inherited (full passthrough).
pub fn execute_passthrough(binary_path: &PathBuf, args: &[String]) -> io::Result<ExitStatus> {
    Command::new(binary_path)
        .args(args)
        .env_remove(HOOK_ENV)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
}

/// Decodes raw process output bytes to UTF-8.
///
/// On Unix this is a thin `String::from_utf8_lossy`. On Windows, valid UTF-8 takes the
/// fast path and non-UTF-8 bytes fall back to the active OEM/ANSI console code page
/// (`GetOEMCP` / `GetACP`) so localized Windows builds keep readable diagnostics.
#[cfg(not(windows))]
pub fn decode_console_bytes(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

#[cfg(windows)]
pub fn decode_console_bytes(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return std::borrow::Cow::Borrowed(s);
    }
    unsafe extern "system" {
        fn GetOEMCP() -> u32;
        fn GetACP() -> u32;
    }
    let oem = unsafe { GetOEMCP() };
    let acp = unsafe { GetACP() };
    let enc = u16::try_from(oem)
        .ok()
        .and_then(codepage::to_encoding)
        .or_else(|| u16::try_from(acp).ok().and_then(codepage::to_encoding));
    if let Some(enc) = enc {
        let (decoded, _, _) = enc.decode(bytes);
        return decoded;
    }
    String::from_utf8_lossy(bytes)
}
