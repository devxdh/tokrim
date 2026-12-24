//! Phase 3 offline tests for MIT declarative TOML filters and `tkr trust`.

use std::fs;

use tokrim::filters::{
    is_repo_trusted, load_builtin_filters, parse_filters_toml, revoke_repo, run_inline_tests,
    trust_repo,
};

#[test]
fn all_embedded_builtin_filters_compile_and_pass_inline_tests() {
    let filters = load_builtin_filters().expect("builtins.toml must compile cleanly");
    assert!(filters.len() >= 15, "expected at least 15 built-in filters");

    let (passed, failures) = run_inline_tests(&filters);
    assert!(
        failures.is_empty(),
        "built-in filter tests failed: {failures:?}"
    );
    assert!(passed >= 15);
}

#[test]
fn declarative_filter_groups_repeats_and_caps_lines() {
    let toml = r#"
[[filters]]
name = "demo"
match_command = '^demo\b'
strip_ansi = true
strip_lines_matching = ['^#']
group_repeated = true
max_lines = 3
"#;
    let filters = parse_filters_toml(toml).unwrap();
    let f = &filters[0];
    assert!(f.matches("demo --check"));
    assert!(!f.matches("other --check"));

    let out = f.apply("# comment\nwarn A\nwarn A\nwarn B\nwarn C\nwarn D\n");
    assert_eq!(
        out,
        "warn A (x2)\nwarn B\nwarn C\n... (1 more lines omitted)"
    );
}

#[test]
fn trust_and_revoke_repo_gate_project_filters() {
    let dir = std::env::temp_dir().join(format!("tokrim-phase3-trust-{:016x}", fastrand::u64(..)));
    let repo = dir.join("repo");
    fs::create_dir_all(&repo).unwrap();
    let trust_file = dir.join("trusted_repos.txt");

    assert!(!is_repo_trusted(&repo, &trust_file));
    trust_repo(&repo, &trust_file).unwrap();
    assert!(is_repo_trusted(&repo, &trust_file));
    // Idempotent second call
    trust_repo(&repo, &trust_file).unwrap();
    assert_eq!(fs::read_to_string(&trust_file).unwrap().lines().count(), 1);
    assert!(revoke_repo(&repo, &trust_file).unwrap());
    assert!(!is_repo_trusted(&repo, &trust_file));

    let _ = fs::remove_dir_all(&dir);
}
