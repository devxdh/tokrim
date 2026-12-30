//! Unified offline integration test binary for `tokrim` (`tkr`).
//!
//! Organized by architecture layer so Cargo compiles and links a single offline
//! test binary instead of 17 separate ones:
//! - `cargo test --test offline cli::`
//! - `cargo test --test offline hooks::`
//! - `cargo test --test offline transformers::`
//! - `cargo test --test offline safety::`
//! - `cargo test --test offline tools::`

mod cli;
mod common;
mod hooks;
mod safety;
mod tools;
mod transformers;
