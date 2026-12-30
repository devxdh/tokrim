//! Shared helpers for offline integration tests.

use std::fs;
use std::path::PathBuf;

/// Converts a slice of string literals into owned `Vec<String>`.
pub fn s(slice: &[&str]) -> Vec<String> {
    slice.iter().map(|v| (*v).to_string()).collect()
}

/// Creates and returns a unique temporary directory under `std::env::temp_dir()`.
pub fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tkr-test-{label}-{:016x}", fastrand::u64(..)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

/// Reads raw bytes of a captured fixture file from `tests/fixtures/<name>`.
pub fn fixture(name: &str) -> Vec<u8> {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests/fixtures");
    path.push(name);
    fs::read(&path).unwrap_or_else(|e| panic!("failed to read fixture {}: {}", name, e))
}
