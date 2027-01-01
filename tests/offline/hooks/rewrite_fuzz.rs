//! 100-command shell rewrite fuzzing & real exit-code parity regression suite.
//!
//! Guards against JetBrains Finding 2 (hook command-rewriting edge cases) by verifying:
//! 1. Every rewritten command is valid POSIX shell syntax (`sh -n -c <rewritten>` on Unix).
//! 2. Complex shell constructs (pipes, file redirects, heredocs, command substitutions,
//!    control-flow keywords, mutating subcommands, `find -exec`/`-delete`, `TOKRIM_BYPASS=1`)
//!    are passed through untouched (`None`).
//! 3. Safe constructs (`2>&1`, quoted operators, leading env vars, chained allowlisted commands,
//!    multi-line allowlisted commands) rewrite cleanly without breaking quoting or semantics.
//! 4. Real local commands executed via `tkr` preserve exact exit codes (both 0 and non-zero)
//!    and decision-critical output/error lines.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::json;
use tokrim::hook::rewrite_command;

/// Commands that MUST be rewritten (all single- or multi-segment safe allowlisted invocations).
const MUST_REWRITE: &[&str] = &[
    // Git read-only commands & quoting edge cases
    "git status",
    "git diff",
    "git diff HEAD~1 -- src/main.rs",
    "git diff -- 'src/file with spaces.rs'",
    "git log -n 10",
    "git log --grep='foo && bar | baz' -n 5",
    "git show HEAD",
    "git branch -a",
    "git stash list",
    "git status 2>&1",
    "GIT_PAGER=cat git log -n 5",
    // Ripgrep / grep with regex metacharacters inside quotes
    "rg 'fn main' src/",
    "rg -n \"foo|bar\" src/",
    "rg -l 'foo' src/",
    "rg -C 3 '(alpha|beta)' tests/",
    "rg --glob '*.rs' 'TOKRIM_HOOK' src/",
    "grep -rn 'TODO' src/",
    "grep -E 'err|warn' src/main.rs 2>&1",
    // Find / ls / tree safe invocations
    "find src -name '*.rs'",
    "find src -type f -name '*.rs'",
    "ls -la",
    "ls -la /tmp",
    "ls -R src",
    "tree src",
    // Rust / Cargo
    "cargo check",
    "cargo check --all-targets --locked",
    "cargo test --locked",
    "cargo test --test offline hooks:: 2>&1",
    "cargo clippy --all-targets -- -D warnings",
    "cargo build --release",
    "RUSTFLAGS='-D warnings' cargo check",
    // Python
    "pytest",
    "pytest tests/ -k 'auth or token'",
    "pytest -v 2>&1",
    "python3 -m pytest tests/",
    "python -m pytest tests/ -k smoke",
    "python3 -u -m pytest tests/",
    "python3 -m mypy src/",
    "python3 -m ruff check src/",
    "python3 -m unittest discover tests/",
    "ruff check src/",
    "mypy src/",
    "uv pip list",
    // Go
    "go test ./...",
    "go vet ./...",
    "go build ./...",
    "CGO_ENABLED=0 go test ./...",
    // JS / TS
    "vitest run",
    "jest --ci",
    "tsc --noEmit",
    "eslint src/",
    "oxlint src/",
    "biome check src/",
    "prettier --check src/",
    "npm test",
    "pnpm test",
    "yarn test",
    "bun test",
    // GitHub / GitLab / HTTP / Cloud / Containers
    "gh pr view 42",
    "gh pr list --limit 20",
    "gh pr checks 42",
    "gh issue view 10",
    "gh run view 999 --log-failed",
    "gh api repos/devxdh/tokrim/releases/latest",
    "glab mr list",
    "kubectl get pods -A",
    "kubectl describe pod web-1",
    "kubectl logs deploy/api --tail=100",
    "docker ps -a",
    "docker images",
    "docker logs my-container --tail 50",
    "docker inspect my-container",
    "curl -sL https://example.com/api",
    "wget -qO- https://example.com/docs",
    "terraform plan",
    "golangci-lint run",
    // Safe stderr discard (`2>/dev/null`) and harmless `|| true` / `|| :`
    "rg 'foo' src/ 2>/dev/null",
    "cargo test || true",
    "rg -n foo src/ || :",
    "git status --short && rg -n foo src/ || true",
    "cd src && cargo test --locked 2>/dev/null || true",
    "git status 2>/dev/null && git log -n 3 || true; git branch",
    // Chains, multi-line, and legacy `rtk` stripping
    "git status && git diff --stat",
    "cargo check && cargo test --locked",
    "cd src && rg 'unwrap' .",
    "git status; git branch",
    "git status\ngit log -n 3",
    "# Check if it's ready (v2)\ngh api repos/tokio-rs/tokio/license",
    "# Let's run tests for this module\ncargo test --locked",
    "rtk git status",
    "rtk cargo test --locked",
];

/// Commands that MUST NOT be rewritten (`None`) to avoid ever breaking shell semantics,
/// user filters, redirects, mutating operations, or interactive sessions.
const MUST_BYPASS: &[&str] = &[
    // Empty / whitespace / already wrapped / explicit bypass
    "",
    "   ",
    "tkr git status",
    "TOKRIM_HOOK=1 tkr git status",
    "TOKRIM_BYPASS=1 git status",
    "TOKRIM_BYPASS=1 cargo test",
    // User pipes & real fallback chains
    "git log -n 10 | grep feat",
    "gh api repos/devxdh/tokrim | jq .stargazers_count",
    "rg 'foo' src/ | head -n 20",
    "git diff || echo failed",
    "cargo test || true foo",
    "cargo test || true > out.txt",
    "curl -sL https://example.com | wc -l",
    // File & stream redirects (except safe 2>&1, 1>&2, 2>/dev/null)
    "git diff > patch.diff",
    "git log >> history.txt",
    "cargo test > test.log 2>&1",
    "rg 'foo' src/ 2> err.log",
    "rg 'foo' src/ 1>/dev/null",
    "rg 'foo' src/ &>/dev/null",
    "rg 'foo' src/ 2>>/dev/null",
    "python3 -m pytest --pdb tests/",
    "python3 -m pytest -s tests/",
    "python3 -m http.server 8000",
    "python3 script.py",
    "python3 -c 'print(1)'",
    "curl -sL https://example.com -o page.html",
    "curl -sLO https://example.com/archive.tar.gz",
    "curl -I https://example.com",
    "grep foo < input.txt",
    // Heredocs, here-strings, command substitution, process substitution
    "cat <<'EOF'\ngit status\nEOF",
    "git commit -m \"$(cat <<'EOF'\nfix: msg\nEOF\n)\"",
    "rg $(echo foo) src/",
    "git show `git rev-parse HEAD`",
    "grep foo <<< 'foo bar'",
    // Shell control flow & subshells
    "if true; then git status; fi",
    "for f in a b; do git log -n 1 $f; done",
    "while read -r l; do echo $l; done",
    "(cd src && git status)",
    "{ git status; }",
    // Mutating / interactive / streaming / custom-format commands
    "git commit -m 'hello'",
    "git push origin main",
    "git checkout -b new-branch",
    "git reset --hard HEAD",
    "git status --porcelain",
    "git log --oneline -n 5",
    "git diff --name-only",
    "git branch -D old",
    "gh pr create --title x",
    "gh api -X POST repos/a/b/issues",
    "gh pr view 1 --jq .title",
    "gh pr view 1 --web",
    "kubectl apply -f deploy.yaml",
    "kubectl delete pod foo",
    "kubectl logs -f deploy/api",
    "kubectl get pods -o jsonpath='{.items[*].metadata.name}'",
    "docker run --rm alpine sh",
    "docker logs -f web",
    "docker ps --format '{{.Names}}'",
    "pytest -s",
    "pytest --pdb",
    "pytest --collect-only",
    "cargo test -- --nocapture",
    "cargo test --message-format=json",
    "find . -name '*.tmp' -delete",
    "find . -name '*.rs' -exec wc -l {} +",
    "find . -name '*.rs' -printf '%p\\n'",
    "rg --json 'foo' src/",
    "grep -l 'foo' src/",
    "git grep -l 'foo'",
    "ls --help",
    "cargo --version",
];

#[test]
fn fuzz_100_plus_shell_commands_rewrite_and_bypass_safely() {
    assert!(
        MUST_REWRITE.len() + MUST_BYPASS.len() >= 100,
        "expected >= 100 fuzz cases, got {}",
        MUST_REWRITE.len() + MUST_BYPASS.len()
    );

    for &cmd in MUST_REWRITE {
        let rewritten = rewrite_command(cmd)
            .unwrap_or_else(|| panic!("expected rewrite for safe command: {cmd:?}"));
        assert!(
            rewritten.contains("tkr "),
            "rewritten command should invoke tkr: {cmd:?} -> {rewritten:?}"
        );
        #[cfg(unix)]
        {
            let status = Command::new("/bin/sh")
                .args(["-n", "-c", &rewritten])
                .status()
                .expect("run /bin/sh -n");
            assert!(
                status.success(),
                "rewritten command failed POSIX `sh -n` syntax check:\n  raw: {cmd}\n  out: {rewritten}"
            );
        }
    }

    for &cmd in MUST_BYPASS {
        let rewritten = rewrite_command(cmd);
        assert!(
            rewritten.is_none(),
            "unsafe/bypass command MUST NOT be rewritten:\n  raw: {cmd:?}\n  got: {rewritten:?}"
        );
    }

    // Spot-check tricky commands end-to-end through the real `tkr hook claude` and `tkr hook codex` CLIs.
    let bin = env!("CARGO_BIN_EXE_tkr");
    let hook_spot_checks = [
        "git log --grep='foo && bar | baz' -n 5",
        "rg -n \"foo|bar\" src/ 2>&1",
        "cargo check && cargo test --locked",
        "git status\ngit log -n 3",
        "RUSTFLAGS='-D warnings' cargo check",
    ];
    let empty_home =
        std::env::temp_dir().join(format!("tkr-fuzz-empty-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&empty_home);
    std::fs::create_dir_all(&empty_home).expect("create empty home");
    for &cmd in &hook_spot_checks {
        let payload = json!({
            "tool_name": "Bash",
            "tool_input": { "command": cmd }
        })
        .to_string();
        for harness in ["claude", "codex"] {
            let mut child = Command::new(bin)
                .args(["hook", harness])
                .env("HOME", &empty_home)
                .env("USERPROFILE", &empty_home)
                .env("TOKRIM_NO_UPDATE_CHECK", "1")
                .current_dir(&empty_home)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("spawn tkr hook");
            child
                .stdin
                .as_mut()
                .unwrap()
                .write_all(payload.as_bytes())
                .unwrap();
            let output = child.wait_with_output().unwrap();
            assert!(
                output.status.success(),
                "tkr hook {harness} failed on {cmd:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let val: serde_json::Value =
                serde_json::from_slice(&output.stdout).expect("valid hook JSON");
            assert_eq!(
                val["hookSpecificOutput"]["hookEventName"].as_str(),
                Some("PreToolUse")
            );
            let expected_decision = match harness {
                "claude" => None,
                _ => Some("allow"),
            };
            assert_eq!(
                val["hookSpecificOutput"]["permissionDecision"].as_str(),
                expected_decision,
                "{harness} hook permissionDecision mismatch for {cmd:?}"
            );
            let out_cmd = val["hookSpecificOutput"]["updatedInput"]["command"]
                .as_str()
                .expect("updatedInput.command");
            assert!(
                out_cmd.contains("tkr "),
                "{harness} hook command missing tkr: {out_cmd}"
            );
            #[cfg(unix)]
            {
                let status = Command::new("/bin/sh")
                    .args(["-n", "-c", out_cmd])
                    .status()
                    .expect("run /bin/sh -n on hook cmd");
                assert!(
                    status.success(),
                    "{harness} hook command failed `sh -n`: {out_cmd}"
                );
            }
        }
    }
    let _ = std::fs::remove_dir_all(&empty_home);
}

#[test]
fn real_execution_exit_code_and_error_parity_matches_raw() {
    let bin = env!("CARGO_BIN_EXE_tkr");
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut cases: Vec<(&[&str], bool, &str)> = vec![
        // (args, expect_success, required_substring)
        // Detached HEAD checkouts in CI print `HEAD detached at ...` rather than `* <branch>`.
        (&["git", "status"], true, ""),
        (&["git", "log", "-n", "3"], true, ""),
        (
            &["git", "show", "--definitely-not-a-real-git-flag-xyz"],
            false,
            "unrecognized",
        ),
    ];
    #[cfg(unix)]
    {
        cases.push((&["ls", "-la", "Cargo.toml"], true, "Cargo.toml"));
        cases.push((
            &["find", "src", "-maxdepth", "1", "-name", "main.rs"],
            true,
            "main.rs",
        ));
    }

    for &(args, expect_ok, must_contain) in &cases {
        let raw = Command::new(args[0])
            .args(&args[1..])
            .output()
            .unwrap_or_else(|e| panic!("failed running raw {:?}: {e}", args));
        let wrapped = Command::new(bin)
            .args(args)
            .env("TOKRIM_NO_UPDATE_CHECK", "1")
            .output()
            .unwrap_or_else(|e| panic!("failed running tkr {:?}: {e}", args));

        assert_eq!(
            raw.status.code(),
            wrapped.status.code(),
            "exit code mismatch for {:?}: raw={:?} tkr={:?}",
            args,
            raw.status.code(),
            wrapped.status.code()
        );
        assert_eq!(
            wrapped.status.success(),
            expect_ok,
            "unexpected success state for {:?}",
            args
        );

        if !must_contain.is_empty() {
            let combined = format!(
                "{}{}",
                String::from_utf8_lossy(&wrapped.stdout),
                String::from_utf8_lossy(&wrapped.stderr)
            )
            .to_ascii_lowercase();
            assert!(
                combined.contains(&must_contain.to_ascii_lowercase()),
                "tkr output for {:?} missing {:?}:\n{}",
                args,
                must_contain,
                combined
            );
        }
    }
}
