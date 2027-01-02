//! Shadow Git snapshot engine for `tkr undo`.
//!
//! Captures the full working tree (tracked edits, deletions, and untracked files
//! respecting `.gitignore`) using a temporary `GIT_INDEX_FILE`, writing a commit
//! under hidden `refs/tkr/undo/<session>` so `git log`, `git branch`, `git stash`,
//! and `.git/index` are never touched.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use super::truncate_chars;
use crate::sessions;

/// Hidden ref namespace holding `tkr undo` snapshot chains.
pub const UNDO_REF_PREFIX: &str = "refs/tkr/undo/";

/// Skip snapshot if any single untracked file exceeds this size (avoids `.git/objects` bloat).
const MAX_UNTRACKED_FILE_BYTES: u64 = 50 * 1024 * 1024;

/// Automatically prune refs older than this many days on a throttled 24h schedule.
const AUTO_PRUNE_DAYS: u64 = 14;

/// Minimum interval between automatic prune passes inside a repo.
const AUTO_PRUNE_INTERVAL_SECS: i64 = 86_400;

/// Metadata stored as JSON inside each shadow commit message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub cmd: String,
    pub tool: String,
    pub session: String,
    pub ts: i64,
    pub kind: String,
}

/// One recorded snapshot entry returned by [`list_snapshots`].
#[derive(Debug, Clone, Serialize)]
pub struct SnapshotRecord {
    pub index: usize,
    pub commit: String,
    pub short_id: String,
    pub ref_name: String,
    pub cmd: String,
    pub tool: String,
    pub session: String,
    pub ts: i64,
    pub when: String,
    pub kind: String,
}

/// Result of attempting a shadow snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotOutcome {
    Created(String),
    Unchanged(String),
    Skipped(&'static str),
}

/// Diff summary comparing live working tree against a target snapshot.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RestorePlan {
    pub commit: String,
    pub short_id: String,
    pub modified_or_deleted: Vec<String>,
    pub added_after: Vec<String>,
}

/// RAII wrapper ensuring our temporary shadow index file is always deleted.
struct TempIndex(PathBuf);

impl TempIndex {
    fn new(git_dir: Option<&Path>) -> Self {
        let name = format!(
            "tkr-undo-idx-{}-{:016x}",
            std::process::id(),
            fastrand::u64(..)
        );
        // Prefer `.git/` when writable so the index stays on the same filesystem.
        let path = if let Some(gd) = git_dir
            && gd.is_dir()
        {
            gd.join(name)
        } else {
            std::env::temp_dir().join(name)
        };
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Returns `false` when `TOKRIM_UNDO=0` is set.
pub fn is_undo_enabled() -> bool {
    std::env::var_os("TOKRIM_UNDO").is_none_or(|v| v != "0")
}

/// Returns the Git repository root containing `dir`, or `None` if outside Git.
pub fn find_git_root(dir: &Path) -> Option<PathBuf> {
    resolve_repo_paths(dir).map(|(root, _)| root)
}

/// Resolves both `--show-toplevel` and `--git-dir` in a single `git rev-parse` call.
fn resolve_repo_paths(dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let out = git_cmd(dir)
        .args(["rev-parse", "--show-toplevel", "--git-dir"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    let mut lines = text.lines();
    let root = PathBuf::from(lines.next()?.trim());
    if root.as_os_str().is_empty() {
        return None;
    }
    let gd_raw = lines.next().map(str::trim).unwrap_or(".git");
    let gd_path = PathBuf::from(gd_raw);
    let git_dir = if gd_path.is_absolute() {
        gd_path
    } else {
        dir.join(gd_path)
    };
    Some((root, git_dir))
}

fn resolve_git_dir(repo_root: &Path) -> Option<PathBuf> {
    resolve_repo_paths(repo_root).map(|(_, gd)| gd)
}

/// Captures the current working tree (tracked + untracked, honoring `.gitignore`)
/// into hidden ref `refs/tkr/undo/<safe-session>`.
pub fn take_snapshot(
    dir: &Path,
    cmd: &str,
    tool: &str,
    session: Option<&str>,
    kind: &str,
) -> SnapshotOutcome {
    if !is_undo_enabled() {
        return SnapshotOutcome::Skipped("disabled by TOKRIM_UNDO=0");
    }
    let Some((repo_root, git_dir)) = resolve_repo_paths(dir) else {
        return SnapshotOutcome::Skipped("not a git repository");
    };
    take_snapshot_inner(&repo_root, Some(&git_dir), cmd, tool, session, kind)
}

/// Same as [`take_snapshot`] when the repo root is already resolved.
pub fn take_snapshot_at_root(
    repo_root: &Path,
    cmd: &str,
    tool: &str,
    session: Option<&str>,
    kind: &str,
) -> SnapshotOutcome {
    let git_dir = resolve_git_dir(repo_root);
    take_snapshot_inner(repo_root, git_dir.as_deref(), cmd, tool, session, kind)
}

fn take_snapshot_inner(
    repo_root: &Path,
    git_dir: Option<&Path>,
    cmd: &str,
    tool: &str,
    session: Option<&str>,
    kind: &str,
) -> SnapshotOutcome {
    if has_oversized_untracked(repo_root) {
        return SnapshotOutcome::Skipped("untracked file exceeds 50 MB cap");
    }

    let safe_session = sanitize_ref_segment(session.unwrap_or("default"));
    let ref_name = format!("{UNDO_REF_PREFIX}{safe_session}");

    let Some(tree_hash) = build_working_tree(repo_root, git_dir) else {
        return SnapshotOutcome::Skipped("failed to write shadow tree");
    };

    // Skip writing a duplicate commit when the tree hash matches the tip of this session's ref.
    let parent = resolve_ref(repo_root, &ref_name);
    if let Some(ref p_commit) = parent
        && let Some(p_tree) = resolve_ref(repo_root, &format!("{p_commit}^{{tree}}"))
        && p_tree == tree_hash
    {
        return SnapshotOutcome::Unchanged(p_commit.clone());
    }

    let meta = SnapshotMeta {
        cmd: truncate_chars(cmd.trim(), 240),
        tool: tool.to_string(),
        session: safe_session,
        ts: sessions::now_unix_s(),
        kind: kind.to_string(),
    };
    let msg = serde_json::to_string(&meta).unwrap_or_else(|_| "{}".to_string());

    let mut commit_cmd = git_cmd(repo_root);
    commit_cmd.args(["commit-tree", &tree_hash]);
    if let Some(ref p_commit) = parent {
        commit_cmd.args(["-p", p_commit]);
    }
    commit_cmd.args(["-m", &msg]);
    commit_cmd
        .env("GIT_AUTHOR_NAME", "tkr-undo")
        .env("GIT_AUTHOR_EMAIL", "tkr-undo@localhost")
        .env("GIT_COMMITTER_NAME", "tkr-undo")
        .env("GIT_COMMITTER_EMAIL", "tkr-undo@localhost");

    let Ok(out) = commit_cmd.output() else {
        return SnapshotOutcome::Skipped("failed to run git commit-tree");
    };
    if !out.status.success() {
        return SnapshotOutcome::Skipped("git commit-tree failed");
    }
    let commit_hash = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if commit_hash.is_empty() {
        return SnapshotOutcome::Skipped("empty commit hash");
    }

    let ok = git_cmd(repo_root)
        .args(["update-ref", &ref_name, &commit_hash])
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        return SnapshotOutcome::Skipped("git update-ref failed");
    }
    if kind == "pre" {
        maybe_auto_prune(repo_root, git_dir);
    }
    SnapshotOutcome::Created(commit_hash)
}

/// Drops undo refs older than `AUTO_PRUNE_DAYS` at most once per day per repo.
fn maybe_auto_prune(repo_root: &Path, git_dir: Option<&Path>) {
    let Some(gd) = git_dir.filter(|d| d.is_dir()) else {
        return;
    };
    let marker = gd.join("tkr-undo-last-prune");
    let now_s = sessions::now_unix_s();
    let last_s = fs::read_to_string(&marker)
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(0);
    if now_s.saturating_sub(last_s) < AUTO_PRUNE_INTERVAL_SECS {
        return;
    }
    let _ = fs::write(&marker, format!("{now_s}\n"));
    let _ = prune_snapshots(repo_root, Some(AUTO_PRUNE_DAYS));
}

/// Lists snapshots across `refs/tkr/undo/*` (or one `--session`), newest first.
pub fn list_snapshots(
    repo_root: &Path,
    session_filter: Option<&str>,
    max_items: Option<usize>,
) -> Vec<SnapshotRecord> {
    let refs: Vec<String> = if let Some(sid) = session_filter {
        let name = format!("{UNDO_REF_PREFIX}{}", sanitize_ref_segment(sid));
        if resolve_ref(repo_root, &name).is_some() {
            vec![name]
        } else {
            Vec::new()
        }
    } else {
        list_undo_refs(repo_root)
    };

    let now_s = sessions::now_unix_s();
    let mut records = Vec::new();

    for ref_name in refs {
        let mut cmd = git_cmd(repo_root);
        cmd.arg("log");
        if let Some(limit) = max_items {
            cmd.arg(format!("-n{}", limit.max(20)));
        }
        let out = cmd
            .args(["--format=%H%x00%ct%x00%B%x1e", &ref_name])
            .output();
        let Ok(out) = out else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        for chunk in text.split('\x1e') {
            let trimmed = chunk.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut parts = trimmed.splitn(3, '\0');
            let Some(commit) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let fallback_ts = parts
                .next()
                .and_then(|s| s.trim().parse::<i64>().ok())
                .unwrap_or(0);
            let body = parts.next().unwrap_or("").trim();
            let meta = serde_json::from_str::<SnapshotMeta>(body).ok();
            let ts = meta
                .as_ref()
                .map(|m| m.ts)
                .filter(|&t| t > 0)
                .unwrap_or(fallback_ts);
            let short_id = short_hash(commit);
            let fallback_session = ref_name
                .strip_prefix(UNDO_REF_PREFIX)
                .unwrap_or("default")
                .to_string();
            records.push(SnapshotRecord {
                index: 0,
                commit: commit.to_string(),
                short_id,
                ref_name: ref_name.clone(),
                cmd: meta.as_ref().map(|m| m.cmd.clone()).unwrap_or_default(),
                tool: meta
                    .as_ref()
                    .map(|m| m.tool.clone())
                    .unwrap_or_else(|| "shell".to_string()),
                session: meta
                    .as_ref()
                    .map(|m| m.session.clone())
                    .unwrap_or(fallback_session),
                ts,
                when: sessions::format_human_time(ts, now_s),
                kind: meta
                    .as_ref()
                    .map(|m| m.kind.clone())
                    .unwrap_or_else(|| "pre".to_string()),
            });
        }
    }

    records.sort_by_key(|r| std::cmp::Reverse(r.ts));
    if let Some(limit) = max_items {
        records.truncate(limit);
    }
    for (idx, rec) in records.iter_mut().enumerate() {
        rec.index = idx + 1;
    }
    records
}

/// Validates that `rel` is a safe repository-relative path outside `.git/`.
/// Uses `Path::components()` so names like `src/foo..bar.rs` are allowed while
/// `..`, absolute paths, Windows drive prefixes, and `.git/...` are rejected.
pub(super) fn is_safe_repo_rel_path(rel: &str) -> Option<PathBuf> {
    if rel.is_empty() || rel.contains('\0') {
        return None;
    }
    let normalized = rel.replace('\\', "/");
    let stripped = normalized.strip_prefix("./").unwrap_or(&normalized);
    if stripped.is_empty() || stripped.starts_with('/') {
        return None;
    }
    // Reject Windows drive-letter prefixes (`C:/...`) even when checked on Unix.
    let b = stripped.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return None;
    }
    let mut clean = PathBuf::new();
    let mut first = true;
    for comp in Path::new(stripped).components() {
        match comp {
            Component::CurDir => continue,
            Component::Normal(seg) => {
                if first && seg.to_string_lossy().eq_ignore_ascii_case(".git") {
                    return None;
                }
                first = false;
                clean.push(seg);
            }
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!clean.as_os_str().is_empty()).then_some(clean)
}

/// Returns the unified diff between `target_commit` and the current working tree
/// (optionally scoped to a file or directory `path_filter`), without modifying `.git/index`.
pub fn diff_snapshot(
    repo_root: &Path,
    target_commit: &str,
    path_filter: Option<&str>,
    color: bool,
) -> Result<String, String> {
    let clean_filter = match path_filter {
        Some(raw) => {
            let safe = is_safe_repo_rel_path(raw)
                .ok_or_else(|| format!("invalid repository-relative path '{raw}'"))?;
            Some(rel_path_to_git(&safe))
        }
        None => None,
    };
    let git_dir = resolve_git_dir(repo_root);
    let target_tree = resolve_ref(repo_root, &format!("{target_commit}^{{tree}}"))
        .ok_or_else(|| format!("snapshot '{}' not found", short_hash(target_commit)))?;
    let current_tree = build_working_tree(repo_root, git_dir.as_deref())
        .ok_or_else(|| "failed to inspect working tree".to_string())?;
    if target_tree == current_tree {
        return Ok(String::new());
    }
    let color_flag = if color {
        "--color=always"
    } else {
        "--color=never"
    };
    let mut cmd = git_cmd(repo_root);
    cmd.args([
        "-c",
        "core.quotepath=false",
        "diff-tree",
        "-r",
        "-p",
        "--no-renames",
        color_flag,
        &target_tree,
        &current_tree,
    ]);
    if let Some(ref rel) = clean_filter {
        cmd.args(["--", rel]);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("git diff-tree failed: {e}"))?;
    if !out.status.success() {
        return Err("git diff-tree failed".to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Computes which files would be restored or removed when reverting to `target_commit`.
pub fn plan_restore(repo_root: &Path, target_commit: &str) -> Result<RestorePlan, String> {
    let git_dir = resolve_git_dir(repo_root);
    let (plan, _) = plan_restore_with_tree(repo_root, git_dir.as_deref(), target_commit, None)?;
    Ok(plan)
}

/// Same as [`plan_restore`], scoped to a single file or directory path.
pub fn plan_restore_path(
    repo_root: &Path,
    target_commit: &str,
    rel_path: &str,
) -> Result<RestorePlan, String> {
    let safe_rel = is_safe_repo_rel_path(rel_path)
        .ok_or_else(|| format!("invalid repository-relative path '{rel_path}'"))?;
    let git_rel = rel_path_to_git(&safe_rel);
    let git_dir = resolve_git_dir(repo_root);
    let (plan, _) =
        plan_restore_with_tree(repo_root, git_dir.as_deref(), target_commit, Some(&git_rel))?;
    if plan.modified_or_deleted.is_empty()
        && plan.added_after.is_empty()
        && !path_exists_in_snapshot(repo_root, target_commit, &git_rel)
        && !repo_root.join(&safe_rel).exists()
    {
        return Err(format!(
            "path '{git_rel}' does not exist in snapshot {}",
            short_hash(target_commit)
        ));
    }
    Ok(plan)
}

fn path_matches_filter(candidate: &str, filter: &str) -> bool {
    candidate == filter
        || candidate
            .strip_prefix(filter)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn path_exists_in_snapshot(repo_root: &Path, target_commit: &str, git_rel: &str) -> bool {
    let spec = format!("{target_commit}:{git_rel}");
    git_cmd(repo_root)
        .args(["cat-file", "-e", &spec])
        .status()
        .is_ok_and(|s| s.success())
}

fn plan_restore_with_tree(
    repo_root: &Path,
    git_dir: Option<&Path>,
    target_commit: &str,
    path_filter: Option<&str>,
) -> Result<(RestorePlan, String), String> {
    let target_tree = resolve_ref(repo_root, &format!("{target_commit}^{{tree}}"))
        .ok_or_else(|| format!("snapshot '{}' not found", short_hash(target_commit)))?;
    let current_tree = build_working_tree(repo_root, git_dir)
        .ok_or_else(|| "failed to inspect working tree".to_string())?;

    let mut modified_or_deleted = Vec::new();
    let mut added_after = Vec::new();

    if target_tree != current_tree {
        let out = git_cmd(repo_root)
            .args([
                "-c",
                "core.quotepath=false",
                "diff-tree",
                "-r",
                "--name-status",
                "--no-renames",
                "-z",
                &target_tree,
                &current_tree,
            ])
            .output()
            .map_err(|e| format!("git diff-tree failed: {e}"))?;
        if !out.status.success() {
            return Err("git diff-tree returned non-zero status".to_string());
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        let mut iter = raw.split('\0');
        while let Some(status) = iter.next() {
            if status.is_empty() {
                break;
            }
            let Some(path) = iter.next() else {
                break;
            };
            if is_safe_repo_rel_path(path).is_none() {
                continue;
            }
            if let Some(filter) = path_filter
                && !path_matches_filter(path, filter)
            {
                continue;
            }
            if status == "A" {
                added_after.push(path.to_string());
            } else {
                modified_or_deleted.push(path.to_string());
            }
        }
    }

    Ok((
        RestorePlan {
            commit: target_commit.to_string(),
            short_id: short_hash(target_commit),
            modified_or_deleted,
            added_after,
        },
        target_tree,
    ))
}

/// Restores the entire working tree to `target_commit`, saving a `pre-undo` safety
/// snapshot first so the user can always undo the undo. Never mutates `.git/index`.
pub fn restore_snapshot(repo_root: &Path, target_commit: &str) -> Result<RestorePlan, String> {
    restore_inner(repo_root, target_commit, None)
}

/// Restores a single file or directory `rel_path` from `target_commit` (removing files added
/// under it after the snapshot and leaving `.git/index` and unrelated paths untouched).
pub fn restore_path(
    repo_root: &Path,
    target_commit: &str,
    rel_path: &str,
) -> Result<RestorePlan, String> {
    let safe_rel = is_safe_repo_rel_path(rel_path)
        .ok_or_else(|| format!("invalid repository-relative path '{rel_path}'"))?;
    let git_rel = rel_path_to_git(&safe_rel);
    restore_inner(repo_root, target_commit, Some(&git_rel))
}

fn restore_inner(
    repo_root: &Path,
    target_commit: &str,
    path_filter: Option<&str>,
) -> Result<RestorePlan, String> {
    if resolve_ref(repo_root, &format!("{target_commit}^{{commit}}")).is_none() {
        return Err(format!(
            "snapshot '{}' does not exist",
            short_hash(target_commit)
        ));
    }
    if has_oversized_untracked(repo_root) {
        return Err(
            "refusing to overwrite working tree: untracked file exceeds 50 MB backup cap (move it or retry with TOKRIM_UNDO=0)"
                .to_string(),
        );
    }

    let git_dir = resolve_git_dir(repo_root);
    let (plan, target_tree) =
        plan_restore_with_tree(repo_root, git_dir.as_deref(), target_commit, path_filter)?;
    if plan.modified_or_deleted.is_empty() && plan.added_after.is_empty() {
        if let Some(git_rel) = path_filter
            && !path_exists_in_snapshot(repo_root, target_commit, git_rel)
            && !repo_root.join(git_rel).exists()
        {
            return Err(format!(
                "path '{git_rel}' does not exist in snapshot {}",
                short_hash(target_commit)
            ));
        }
        return Ok(plan);
    }

    // Save current state before overwriting so the user can revert an accidental undo.
    let backup_label = match path_filter {
        Some(rel) => format!("tkr undo --path {rel}"),
        None => "tkr undo backup".to_string(),
    };
    if is_undo_enabled()
        && let SnapshotOutcome::Skipped(reason) = take_snapshot_inner(
            repo_root,
            git_dir.as_deref(),
            &backup_label,
            "undo",
            Some("undo-backup"),
            "pre-undo",
        )
    {
        return Err(format!(
            "backup snapshot failed ({reason}); nothing changed"
        ));
    }

    // Restore only changed files via a temporary shadow index so `.git/index` is untouched.
    if !plan.modified_or_deleted.is_empty() {
        let temp_idx = TempIndex::new(git_dir.as_deref());
        let read_ok = git_cmd(repo_root)
            .env("GIT_INDEX_FILE", temp_idx.path())
            .args(["read-tree", &target_tree])
            .status()
            .is_ok_and(|s| s.success());
        if !read_ok {
            return Err("git read-tree failed".to_string());
        }
        let mut child = git_cmd(repo_root)
            .env("GIT_INDEX_FILE", temp_idx.path())
            .stdin(Stdio::piped())
            .args(["checkout-index", "-f", "-z", "--stdin"])
            .spawn()
            .map_err(|e| format!("git checkout-index failed: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let payload = format!("{}\0", plan.modified_or_deleted.join("\0"));
            stdin
                .write_all(payload.as_bytes())
                .map_err(|e| format!("git checkout-index stdin failed: {e}"))?;
        }
        let status = child
            .wait()
            .map_err(|e| format!("git checkout-index wait failed: {e}"))?;
        if !status.success() {
            return Err("git checkout-index failed".to_string());
        }
    }

    // Remove files created after the target snapshot (strictly inside repo root, never via symlinks).
    let canonical_root = fs::canonicalize(repo_root).unwrap_or_else(|_| repo_root.to_path_buf());
    for rel in &plan.added_after {
        let Some(safe_rel) = is_safe_repo_rel_path(rel) else {
            continue;
        };
        let target_path = canonical_root.join(&safe_rel);
        if ancestor_inside_root(&target_path, &canonical_root)
            && (target_path.is_file() || target_path.is_symlink())
        {
            let _ = fs::remove_file(&target_path);
            clean_empty_parents(&target_path, &canonical_root);
        }
    }

    Ok(plan)
}

fn rel_path_to_git(rel: &Path) -> String {
    rel.to_string_lossy().replace('\\', "/")
}

/// Deletes `refs/tkr/undo/*` refs older than `older_than_days` (or all when `None`).
pub fn prune_snapshots(repo_root: &Path, older_than_days: Option<u64>) -> usize {
    let refs = list_undo_refs(repo_root);
    let now_s = sessions::now_unix_s();
    let cutoff =
        older_than_days.map(|d| now_s.saturating_sub(d.min(365_000).saturating_mul(86_400) as i64));
    let mut removed = 0usize;

    for ref_name in refs {
        let should_drop = match cutoff {
            None => true,
            Some(c) => {
                let ts = git_cmd(repo_root)
                    .args(["log", "-n1", "--format=%ct", &ref_name])
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .and_then(|o| String::from_utf8(o.stdout).ok())
                    .and_then(|s| s.trim().parse::<i64>().ok())
                    .unwrap_or(0);
                ts > 0 && ts < c
            }
        };
        if should_drop
            && git_cmd(repo_root)
                .args(["update-ref", "-d", &ref_name])
                .status()
                .is_ok_and(|s| s.success())
        {
            removed += 1;
        }
    }
    removed
}

/// Builds a Git tree hash representing the current working tree using a temp index.
fn build_working_tree(repo_root: &Path, git_dir: Option<&Path>) -> Option<String> {
    let temp_idx = TempIndex::new(git_dir);
    let has_head = resolve_ref(repo_root, "HEAD").is_some();
    let init_ok = if has_head {
        git_cmd(repo_root)
            .env("GIT_INDEX_FILE", temp_idx.path())
            .args(["read-tree", "HEAD"])
            .status()
            .is_ok_and(|s| s.success())
    } else {
        git_cmd(repo_root)
            .env("GIT_INDEX_FILE", temp_idx.path())
            .args(["read-tree", "--empty"])
            .status()
            .is_ok_and(|s| s.success())
    };
    if !init_ok {
        return None;
    }

    let add_ok = git_cmd(repo_root)
        .env("GIT_INDEX_FILE", temp_idx.path())
        .args(["add", "-A"])
        .status()
        .is_ok_and(|s| s.success());
    if !add_ok {
        return None;
    }

    let out = git_cmd(repo_root)
        .env("GIT_INDEX_FILE", temp_idx.path())
        .arg("write-tree")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let hash = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!hash.is_empty()).then_some(hash)
}

fn has_oversized_untracked(repo_root: &Path) -> bool {
    let Ok(out) = git_cmd(repo_root)
        .args([
            "-c",
            "core.quotepath=false",
            "ls-files",
            "--others",
            "--exclude-standard",
            "-z",
        ])
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for rel in text.split('\0') {
        if rel.is_empty() {
            continue;
        }
        if fs::metadata(repo_root.join(rel))
            .map(|m| m.is_file() && m.len() > MAX_UNTRACKED_FILE_BYTES)
            .unwrap_or(false)
        {
            return true;
        }
    }
    false
}

fn list_undo_refs(repo_root: &Path) -> Vec<String> {
    let Ok(out) = git_cmd(repo_root)
        .args(["for-each-ref", "--format=%(refname)", UNDO_REF_PREFIX])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn resolve_ref(repo_root: &Path, spec: &str) -> Option<String> {
    let out = git_cmd(repo_root)
        .args(["rev-parse", "--verify", "--quiet", spec])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let hash = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!hash.is_empty()).then_some(hash)
}

fn git_cmd(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    // Preserve exact bytes on snapshot/restore even when Windows sets core.autocrlf=true.
    cmd.current_dir(dir)
        .args(["-c", "core.autocrlf=false"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

fn ancestor_inside_root(path: &Path, canonical_root: &Path) -> bool {
    let mut cur = path.parent();
    while let Some(dir) = cur {
        if dir.exists() {
            return fs::canonicalize(dir).is_ok_and(|cp| cp.starts_with(canonical_root));
        }
        cur = dir.parent();
    }
    false
}

fn clean_empty_parents(file_path: &Path, root: &Path) {
    let mut cur = file_path.parent();
    while let Some(dir) = cur {
        if dir == root || !dir.starts_with(root) {
            break;
        }
        if fs::remove_dir(dir).is_err() {
            break;
        }
        cur = dir.parent();
    }
}

fn sanitize_ref_segment(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(48)
        .collect();
    if s.is_empty() {
        "default".to_string()
    } else {
        s
    }
}

fn short_hash(commit: &str) -> String {
    commit.chars().take(8).collect()
}
