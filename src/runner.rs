use std::io::{self, Read};
#[cfg(unix)]
use std::os::unix::io::AsRawFd;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::{env, fs};

pub struct ExecutionOutput {
    pub stdout: Vec<u8>,
    pub status: ExitStatus,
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

/// Locates the real target binary (e.g. `gh` or `curl`) in `$PATH`
/// while avoiding resolving to `tkr` itself.
pub fn find_upstream_binary(target_name: &str) -> Option<PathBuf> {
    let current_exe = env::current_exe()
        .ok()
        .and_then(|path| fs::canonicalize(path).ok());
    let path_var = env::var_os("PATH")?;

    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(target_name);
        if candidate.is_file()
            && let Ok(canonical_candidate) = fs::canonicalize(&candidate)
            && Some(&canonical_candidate) != current_exe.as_ref()
        {
            return Some(candidate);
        }
    }
    None
}

/// Spawns the underlying binary with `stdin` and `stderr` inherited so errors and
/// prompts stream directly without buffering, capturing `stdout` for compaction.
pub fn execute_and_capture(
    binary_path: &PathBuf,
    args: &[String],
) -> io::Result<ExecutionOutput> {
    let mut child = Command::new(binary_path)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;

    let mut stdout = Vec::new();
    if let Some(mut out_pipe) = child.stdout.take() {
        out_pipe.read_to_end(&mut stdout)?;
    }

    let status = child.wait()?;
    Ok(ExecutionOutput { stdout, status })
}

/// Executes the underlying binary with all streams inherited (full passthrough).
pub fn execute_passthrough(
    binary_path: &PathBuf,
    args: &[String],
) -> io::Result<ExitStatus> {
    Command::new(binary_path)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
}
