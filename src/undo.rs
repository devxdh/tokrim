//! Shadow Git undo snapshots and command safety guard (`tkr undo`).
//!
//! Snapshots the working tree (tracked + untracked, honoring `.gitignore`) into
//! hidden `refs/tkr/undo/<session>` commits before mutating agent commands, and
//! blocks irreversible actions or repeated identical-command loops.

mod cli;
mod guard;
mod snapshot;

pub use cli::run_undo;
pub use guard::{
    BlockVerdict, check_command_with_retry, check_dangerous_command, is_guard_enabled,
    is_retry_enabled, should_snapshot_command,
};
pub use snapshot::{
    RestorePlan, SnapshotMeta, SnapshotOutcome, SnapshotRecord, UNDO_REF_PREFIX, diff_snapshot,
    find_git_root, is_undo_enabled, list_snapshots, plan_restore, plan_restore_path,
    prune_snapshots, restore_path, restore_snapshot, take_snapshot, take_snapshot_at_root,
};

pub(super) fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}
