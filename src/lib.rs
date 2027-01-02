//! Core library for `tokrim` (`tkr`), a CLI proxy and pipe compactor for `gh`, `curl`, and `wget`.
//!
//! Data flows through four stages:
//! 1. [`router`] inspects the command and output bytes to pick a compaction pipeline.
//! 2. [`runner`] locates the upstream binary in `$PATH` and captures `stdout` up to 32 MB.
//! 3. [`transformer`] cleans the captured payload using format-specific rules.
//! 4. [`spill`] writes the raw output to a private `.raw` file when heavy trimming or capping occurs,
//!    and [`stats`] records byte savings.
//!
//! [`init`], [`hook`], and [`completions`] handle agent setup, `PreToolUse` rewriting, and shell scripts.

pub mod audit;
pub mod autopsy;
pub mod completions;
pub mod dedup;
pub mod discover;
pub mod edit_rescue;
pub mod filters;
pub mod hook;
pub mod init;
pub mod learn;
pub mod mcp;
pub mod outline;
pub mod pack;
pub mod posthook;
pub mod recall;
pub mod review;
pub mod router;
pub mod runner;
pub mod sessions;
pub mod spill;
pub mod stats;
pub mod transformer;
pub mod ui;
pub mod undo;
pub mod update;
pub mod xray;
