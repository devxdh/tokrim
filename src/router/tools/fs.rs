//! Allowlist and bypass parsers for search (`rg`, `grep`) and filesystem (`find`, `ls`, `tree`) tools.

use crate::spill;

/// Returns true when `rg` (ripgrep) should bypass compaction (machine-parsed,
/// count/list-only, explicit `-m` caps, help/version, or searches inside the `.raw` spill dir).
pub(in crate::router) fn rg_should_bypass(args: &[String]) -> bool {
    search_should_bypass(args, true)
}

/// Returns true when `grep` should bypass compaction (machine-parsed,
/// count/list-only, explicit `-m` caps, help/version, or searches inside the `.raw` spill dir).
pub(in crate::router) fn grep_should_bypass(args: &[String]) -> bool {
    search_should_bypass(args, false)
}

fn search_should_bypass(args: &[String], is_rg: bool) -> bool {
    let spill_dir = spill::resolve_spill_dir();
    let spill_prefix = spill_dir.to_string_lossy();
    let mut after_double_dash = false;
    let mut skip_next = false;

    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if !after_double_dash {
            if arg == "--" {
                after_double_dash = true;
                continue;
            }
            if matches!(
                arg.as_str(),
                "--help"
                    | "-h"
                    | "--version"
                    | "-V"
                    | "--quiet"
                    | "--silent"
                    | "--count"
                    | "--count-matches"
                    | "--files-with-matches"
                    | "--files-without-match"
                    | "--json"
                    | "--vimgrep"
                    | "--null"
                    | "--null-data"
                    | "--only-matching"
                    | "--max-count"
                    | "--files"
                    | "--type-list"
                    | "--stats"
            ) || arg.starts_with("--max-count=")
            {
                return true;
            }
            if is_rg && matches!(arg.as_str(), "--heading" | "--pretty") {
                return true;
            }
            // Flags whose value is the next argument so we don't inspect it as bundled short flags.
            if matches!(
                arg.as_str(),
                "-e" | "--regexp"
                    | "-f"
                    | "--file"
                    | "-g"
                    | "--glob"
                    | "-t"
                    | "--type"
                    | "-T"
                    | "--type-not"
                    | "-A"
                    | "--after-context"
                    | "-B"
                    | "--before-context"
                    | "-C"
                    | "--context"
                    | "--color"
                    | "--colour"
                    | "--replace"
                    | "--iglob"
                    | "--sort"
                    | "--sortr"
                    | "--engine"
                    | "--encoding"
            ) {
                skip_next = true;
                continue;
            }
            // Bundled short flags like `-rnq`, `-l`, `-c`, `-o`, `-m5`.
            if arg.starts_with('-') && !arg.starts_with("--") && arg.len() > 1 {
                for ch in arg[1..].chars() {
                    if matches!(ch, 'q' | 'c' | 'l' | 'L' | 'o' | 'Z' | 'z' | 'm') {
                        return true;
                    }
                    // Remaining chars after value-taking short flag belong to its value (e.g. `-eabc`).
                    if matches!(ch, 'e' | 'f' | 'g' | 't' | 'T' | 'A' | 'B' | 'C') {
                        break;
                    }
                }
                continue;
            }
        }

        // Never compact searches against `tkr`'s own `.raw` recovery files.
        if !spill_prefix.is_empty() && arg.contains(spill_prefix.as_ref()) {
            return true;
        }
    }

    false
}
