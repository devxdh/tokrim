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
                    | "--files-without-match"
                    | "--json"
                    | "--vimgrep"
                    | "--null"
                    | "--null-data"
                    | "--only-matching"
                    | "--max-count"
                    | "--type-list"
                    | "--stats"
            ) || arg.starts_with("--max-count=")
            {
                return true;
            }
            if !is_rg && arg == "--files-with-matches" {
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
                    | "-d"
                    | "--max-depth"
                    | "-M"
                    | "--max-columns"
                    | "-j"
                    | "--threads"
            ) || (is_rg && matches!(arg.as_str(), "-r" | "--replace"))
            {
                skip_next = true;
                continue;
            }
            // Bundled short flags like `-rnq`, `-l`, `-c`, `-o`, `-m5`.
            if arg.starts_with('-') && !arg.starts_with("--") && arg.len() > 1 {
                for ch in arg[1..].chars() {
                    if matches!(ch, 'q' | 'c' | 'L' | 'o' | 'Z' | 'z' | 'm')
                        || (!is_rg && ch == 'l')
                    {
                        return true;
                    }
                    // Remaining chars after value-taking short flag belong to its value (e.g. `-eabc`).
                    if matches!(ch, 'e' | 'f' | 'g' | 't' | 'T' | 'A' | 'B' | 'C')
                        || (is_rg && matches!(ch, 'd' | 'M' | 'j'))
                    {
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

/// Returns true when `find` should bypass compaction — strictly excludes mutating,
/// execution, print0/ls/formatted, and help/version invocations.
pub(in crate::router) fn find_should_bypass(args: &[String]) -> bool {
    args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "-delete"
                | "-exec"
                | "-execdir"
                | "-ok"
                | "-okdir"
                | "-fprint"
                | "-fprint0"
                | "-fprintf"
                | "-fls"
                | "-print0"
                | "-printf"
                | "-ls"
                | "-quit"
                | "--help"
                | "-help"
                | "--version"
                | "-version"
        )
    })
}

/// Returns true when `ls` should bypass compaction (scripted `-1`, quoting, full-time,
/// recursive, directory-only, help/version).
pub(in crate::router) fn ls_should_bypass(args: &[String]) -> bool {
    for arg in args {
        if arg == "--" {
            break;
        }
        if matches!(
            arg.as_str(),
            "--help"
                | "--version"
                | "--zero"
                | "--full-time"
                | "--dired"
                | "-1"
                | "-b"
                | "-Q"
                | "-d"
                | "-i"
                | "-Z"
                | "-R"
        ) || arg.starts_with("--quoting-style")
            || arg.starts_with("--time-style")
            || arg.starts_with("--format")
        {
            return true;
        }
        if arg.starts_with('-') && !arg.starts_with("--") && arg.len() > 1 {
            for ch in arg[1..].chars() {
                if matches!(ch, '1' | 'b' | 'Q' | 'd' | 'i' | 'Z' | 'R') {
                    return true;
                }
                if ch == 'I' {
                    break;
                }
            }
        }
    }
    false
}

/// Returns true when `tree` should bypass compaction (JSON/XML/HTML, full paths, `-a`, `-o`, help/version).
pub(in crate::router) fn tree_should_bypass(args: &[String]) -> bool {
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg == "--" {
            break;
        }
        if matches!(
            arg.as_str(),
            "--help" | "--version" | "-J" | "-X" | "-H" | "-f" | "-o" | "--output"
        ) || arg.starts_with("--output=")
        {
            return true;
        }
        if matches!(arg.as_str(), "-I" | "-P" | "-L") {
            skip_next = true;
            continue;
        }
        if arg.starts_with('-') && !arg.starts_with("--") && arg.len() > 1 {
            for ch in arg[1..].chars() {
                if matches!(ch, 'J' | 'X' | 'H' | 'f' | 'o') {
                    return true;
                }
                if matches!(ch, 'I' | 'P' | 'L') {
                    break;
                }
            }
        }
    }
    false
}
