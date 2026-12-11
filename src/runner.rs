use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::io::AsRawFd;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::{env, fs};

/// Hard ceiling (32 MB) for in-memory `stdout` buffering. Above this limit,
/// `tkr` flushes what it buffered and streams the remainder directly to `stdout`
/// so huge accidental binary downloads never cause OOM.
const MAX_CAPTURE_BYTES: usize = 32 * 1024 * 1024;

pub struct ExecutionOutput {
    pub stdout: Vec<u8>,
    pub status: ExitStatus,
    /// True if `stdout` exceeded `MAX_CAPTURE_BYTES` and was streamed directly.
    pub streamed_passthrough: bool,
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

#[cfg(not(unix))]
pub fn stdout_is_regular_file() -> bool {
    false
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

fn resolve_candidate(dir: &std::path::Path, target_name: &str) -> Option<PathBuf> {
    let direct = dir.join(target_name);
    if direct.is_file() {
        return Some(direct);
    }
    #[cfg(windows)]
    if !target_name.ends_with(".exe") {
        let with_exe = dir.join(format!("{}.exe", target_name));
        if with_exe.is_file() {
            return Some(with_exe);
        }
    }
    None
}

/// Checks that `path` has at least one executable bit set on Unix.
#[cfg(unix)]
pub fn is_executable(path: &std::path::Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
pub fn is_executable(path: &std::path::Path) -> bool {
    path.is_file()
}

/// Spawns the underlying binary with `stdin` and `stderr` inherited so errors and
/// prompts stream directly without buffering, capturing `stdout` up to `MAX_CAPTURE_BYTES`.
pub fn execute_and_capture(binary_path: &PathBuf, args: &[String]) -> io::Result<ExecutionOutput> {
    let mut child = Command::new(binary_path)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;

    let mut stdout = Vec::new();
    let mut streamed_passthrough = false;

    if let Some(mut out_pipe) = child.stdout.take() {
        let mut buf = [0u8; 65_536];
        loop {
            let n = out_pipe.read(&mut buf)?;
            if n == 0 {
                break;
            }
            if stdout.len() + n > MAX_CAPTURE_BYTES {
                let mut real_out = io::stdout().lock();
                if let Err(e) =
                    write_streaming_fallback(&mut real_out, &stdout, &buf[..n], &mut out_pipe)
                    && e.kind() != io::ErrorKind::BrokenPipe
                {
                    return Err(e);
                }
                stdout.clear();
                streamed_passthrough = true;
                break;
            }
            stdout.extend_from_slice(&buf[..n]);
        }
    }

    let status = child.wait()?;
    Ok(ExecutionOutput {
        stdout,
        status,
        streamed_passthrough,
    })
}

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

/// Executes the underlying binary with all streams inherited (full passthrough).
pub fn execute_passthrough(binary_path: &PathBuf, args: &[String]) -> io::Result<ExitStatus> {
    Command::new(binary_path)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
}
