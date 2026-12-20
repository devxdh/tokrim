use tokrim::router::{Pipeline, TargetTool, select_pipeline, should_bypass};

fn s(slice: &[&str]) -> Vec<String> {
    slice.iter().map(|v| (*v).to_string()).collect()
}

#[test]
fn pytest_allowlist_and_bypass_flags() {
    use tokrim::hook::rewrite_command;

    assert!(!should_bypass(TargetTool::Pytest, &s(&["-v"])));
    assert!(!should_bypass(
        TargetTool::Pytest,
        &s(&["tests/", "-k", "auth", "--tb=short"])
    ));
    assert!(should_bypass(TargetTool::Pytest, &s(&["--collect-only"])));
    assert!(should_bypass(TargetTool::Pytest, &s(&["--pdb"])));
    assert!(should_bypass(TargetTool::Pytest, &s(&["-s"])));
    assert!(should_bypass(TargetTool::Pytest, &s(&["--capture=no"])));
    assert!(should_bypass(TargetTool::Pytest, &s(&["--version"])));

    assert_eq!(
        select_pipeline(TargetTool::Pytest, &s(&["-v"]), b"test session starts"),
        Pipeline::Pytest
    );
    assert_eq!(
        rewrite_command("pytest -v tests/").as_deref(),
        Some("tkr pytest -v tests/")
    );
    assert_eq!(rewrite_command("pytest -s tests/"), None);
    assert_eq!(rewrite_command("pytest --collect-only"), None);
}

#[test]
fn cargo_allowlist_bypass_and_hook_rewriting() {
    use tokrim::hook::rewrite_command;

    // Allowlisted read-only/safe subcommands & aliases
    for args in [
        vec!["test"],
        vec!["t", "--locked"],
        vec!["build", "--release"],
        vec!["b"],
        vec!["check", "--all-targets"],
        vec!["c"],
        vec!["clippy", "--", "-D", "warnings"],
        vec!["doc", "--no-deps"],
        vec!["bench"],
        vec!["fmt", "--all", "--", "--check"],
        vec!["fmt", "--check"],
        vec!["+nightly", "check"],
    ] {
        assert!(
            !should_bypass(TargetTool::Cargo, &s(&args)),
            "expected allowlisted: {:?}",
            args
        );
    }

    // Mutating, interactive, machine-readable, and help/version invocations bypass
    for args in [
        vec!["run"],
        vec!["publish"],
        vec!["install", "foo"],
        vec!["add", "serde"],
        vec!["fmt"],
        vec!["clean"],
        vec!["test", "--", "--nocapture"],
        vec!["test", "--", "--list"],
        vec!["build", "--message-format=json"],
        vec!["check", "-q"],
        vec!["--version"],
        vec!["--help"],
    ] {
        assert!(
            should_bypass(TargetTool::Cargo, &s(&args)),
            "expected bypass: {:?}",
            args
        );
    }

    assert_eq!(
        select_pipeline(TargetTool::Cargo, &s(&["test"]), b"running 2 tests"),
        Pipeline::Cargo
    );
    assert_eq!(
        rewrite_command("cargo test --locked").as_deref(),
        Some("tkr cargo test --locked")
    );
    assert_eq!(
        rewrite_command("cargo clippy --all-targets -- -D warnings").as_deref(),
        Some("tkr cargo clippy --all-targets -- -D warnings")
    );
    assert_eq!(rewrite_command("cargo fmt"), None);
    assert_eq!(rewrite_command("cargo run --bin app"), None);
}

#[test]
fn gh_api_mutating_methods_bypass_and_new_read_only_routes() {
    assert!(!should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/a/b", "-X", "GET"])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/a/b/issues", "-X", "POST"])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/a/b/issues/1", "--method=DELETE"])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/a/b/issues/1", "-XPATCH"])
    ));
    assert!(!should_bypass(TargetTool::Gh, &s(&["pr", "status"])));
    assert!(!should_bypass(
        TargetTool::Gh,
        &s(&["search", "commits", "fix"])
    ));
    assert_eq!(
        select_pipeline(TargetTool::Gh, &s(&["run", "view", "123"]), b"X job1"),
        Pipeline::List
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&["run", "view", "123", "--log"]),
            b"job\tstep\tline"
        ),
        Pipeline::Logs
    );
}

#[test]
fn jstest_allowlists_bypasses_and_hook_rewriting() {
    use tokrim::hook::rewrite_command;

    // Allowlisted invocations
    assert!(!should_bypass(TargetTool::Vitest, &s(&["run"])));
    assert!(!should_bypass(TargetTool::Jest, &s(&["src/auth.test.ts"])));
    assert!(!should_bypass(TargetTool::Bun, &s(&["test"])));
    assert!(!should_bypass(
        TargetTool::Node,
        &s(&["--test", "test/app.test.mjs"])
    ));

    // Bypassed invocations (watch/ui/json/non-test subcommands)
    assert!(should_bypass(TargetTool::Vitest, &s(&["--watch"])));
    assert!(should_bypass(TargetTool::Vitest, &s(&["--ui"])));
    assert!(should_bypass(TargetTool::Vitest, &s(&["--reporter=json"])));
    assert!(should_bypass(TargetTool::Jest, &s(&["--watchAll"])));
    assert!(should_bypass(TargetTool::Jest, &s(&["--json"])));
    assert!(!should_bypass(TargetTool::Bun, &s(&["install"])));
    assert!(should_bypass(TargetTool::Bun, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Bun, &s(&["test", "--watch"])));
    assert!(should_bypass(TargetTool::Node, &s(&["app.js"])));
    assert!(should_bypass(
        TargetTool::Node,
        &s(&["--test", "--watch", "a.test.mjs"])
    ));
    assert!(should_bypass(
        TargetTool::Node,
        &s(&["--test", "--test-reporter=tap", "a.test.mjs"])
    ));

    assert_eq!(
        select_pipeline(TargetTool::Bun, &s(&["test"]), b"bun test v1.3.14"),
        Pipeline::JsTest
    );
    assert_eq!(
        select_pipeline(TargetTool::Node, &s(&["--test"]), b"tests 1"),
        Pipeline::JsTest
    );
    assert_eq!(
        rewrite_command("bun test tests/").as_deref(),
        Some("tkr bun test tests/")
    );
    assert_eq!(
        rewrite_command("node --test test/a.test.mjs").as_deref(),
        Some("tkr node --test test/a.test.mjs")
    );
    assert_eq!(
        rewrite_command("bun install").as_deref(),
        Some("tkr bun install")
    );
    assert_eq!(rewrite_command("node script.js"), None);
}

#[test]
fn jsdiag_allowlists_bypasses_and_hook_rewriting() {
    use tokrim::hook::rewrite_command;

    // Allowlisted read-only diagnostic commands
    assert!(!should_bypass(TargetTool::Tsc, &s(&["--noEmit"])));
    assert!(!should_bypass(TargetTool::Eslint, &s(&["src/"])));
    assert!(!should_bypass(TargetTool::Biome, &s(&["check", "src/"])));
    assert!(!should_bypass(TargetTool::Biome, &s(&["lint", "."])));
    assert!(!should_bypass(TargetTool::Prettier, &s(&["--check", "."])));
    assert!(!should_bypass(TargetTool::Prettier, &s(&["-c", "src/"])));

    // Bypassed mutating, watch, and machine-readable flags
    assert!(should_bypass(TargetTool::Tsc, &s(&["--watch"])));
    assert!(should_bypass(TargetTool::Tsc, &s(&["--showConfig"])));
    assert!(should_bypass(TargetTool::Eslint, &s(&["--fix", "src/"])));
    assert!(should_bypass(
        TargetTool::Eslint,
        &s(&["--format", "json", "src/"])
    ));
    assert!(should_bypass(
        TargetTool::Biome,
        &s(&["check", "--write", "src/"])
    ));
    assert!(!should_bypass(TargetTool::Biome, &s(&["ci", "."])));
    assert!(should_bypass(TargetTool::Prettier, &s(&["--write", "."])));
    assert!(should_bypass(TargetTool::Prettier, &s(&["src/app.ts"])));

    assert_eq!(
        select_pipeline(TargetTool::Tsc, &s(&["--noEmit"]), b"error TS2322"),
        Pipeline::JsDiag
    );
    assert_eq!(
        rewrite_command("tsc --noEmit").as_deref(),
        Some("tkr tsc --noEmit")
    );
    assert_eq!(
        rewrite_command("biome check src/").as_deref(),
        Some("tkr biome check src/")
    );
    assert_eq!(
        rewrite_command("prettier --check .").as_deref(),
        Some("tkr prettier --check .")
    );
    assert_eq!(rewrite_command("eslint --fix src/"), None);
    assert_eq!(rewrite_command("prettier --write ."), None);
}

#[test]
fn jspkg_and_bundler_allowlists_bypasses_and_hooks() {
    use tokrim::hook::rewrite_command;

    // Allowlisted runners, package ops, and bundlers
    assert!(!should_bypass(TargetTool::Npm, &s(&["test"])));
    assert!(!should_bypass(TargetTool::Npm, &s(&["run", "build"])));
    assert!(!should_bypass(TargetTool::Npm, &s(&["audit"])));
    assert!(!should_bypass(TargetTool::Npm, &s(&["outdated"])));
    assert!(!should_bypass(
        TargetTool::Npm,
        &s(&["install", "--dry-run"])
    ));
    assert!(!should_bypass(TargetTool::Npx, &s(&["tsc", "--noEmit"])));
    assert!(!should_bypass(TargetTool::Npx, &s(&["vite", "build"])));
    assert!(!should_bypass(TargetTool::Pnpm, &s(&["lint"])));
    assert!(!should_bypass(TargetTool::Pnpm, &s(&["run", "typecheck"])));
    assert!(!should_bypass(
        TargetTool::Pnpm,
        &s(&["exec", "eslint", "src/"])
    ));
    assert!(!should_bypass(TargetTool::Yarn, &s(&["test"])));
    assert!(!should_bypass(TargetTool::Yarn, &s(&["audit"])));
    assert!(!should_bypass(TargetTool::Bun, &s(&["run", "build"])));
    assert!(!should_bypass(TargetTool::Bun, &s(&["outdated"])));
    assert!(!should_bypass(TargetTool::Vite, &s(&["build"])));
    assert!(!should_bypass(
        TargetTool::Esbuild,
        &s(&["src/main.ts", "--bundle", "--outdir=dist"])
    ));
    assert!(!should_bypass(TargetTool::Next, &s(&["build"])));

    // Bypassed dev servers, watches, JSON, mutators, unknown npx tools
    assert!(should_bypass(TargetTool::Npm, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Npm, &s(&["run", "start"])));
    assert!(should_bypass(TargetTool::Npm, &s(&["audit", "--json"])));
    assert!(should_bypass(TargetTool::Npm, &s(&["publish"])));
    assert!(should_bypass(TargetTool::Npx, &s(&["create-next-app"])));
    assert!(should_bypass(
        TargetTool::Npx,
        &s(&["eslint", "--fix", "."])
    ));
    assert!(should_bypass(TargetTool::Pnpm, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Yarn, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Bun, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Vite, &s(&["dev"])));
    assert!(should_bypass(TargetTool::Vite, &s(&["build", "--watch"])));
    assert!(should_bypass(TargetTool::Esbuild, &s(&["--watch"])));
    assert!(should_bypass(TargetTool::Next, &s(&["dev"])));
    assert!(should_bypass(TargetTool::Next, &s(&["start"])));

    // Pipeline routing
    assert_eq!(
        select_pipeline(TargetTool::Npm, &s(&["test"]), b"tests 1"),
        Pipeline::JsPkg
    );
    assert_eq!(
        select_pipeline(TargetTool::Bun, &s(&["test"]), b"bun test v1.3"),
        Pipeline::JsTest
    );
    assert_eq!(
        select_pipeline(TargetTool::Bun, &s(&["run", "build"]), b"dist/a.js 10kb"),
        Pipeline::JsPkg
    );
    assert_eq!(rewrite_command("npm test").as_deref(), Some("tkr npm test"));
    assert_eq!(
        rewrite_command("npx tsc --noEmit").as_deref(),
        Some("tkr npx tsc --noEmit")
    );
    assert_eq!(rewrite_command("npm run dev"), None);
    assert_eq!(rewrite_command("vite dev"), None);
}

#[test]
fn go_allowlist_bypass_and_hook_rewriting() {
    use tokrim::hook::rewrite_command;

    assert!(!should_bypass(TargetTool::Go, &s(&["test", "./..."])));
    assert!(!should_bypass(TargetTool::Go, &s(&["build", "./..."])));
    assert!(!should_bypass(TargetTool::Go, &s(&["vet", "./..."])));
    assert!(!should_bypass(TargetTool::Go, &s(&["doc", "fmt.Println"])));

    assert!(should_bypass(TargetTool::Go, &s(&["test", "-json"])));
    assert!(should_bypass(TargetTool::Go, &s(&["run", "main.go"])));
    assert!(should_bypass(TargetTool::Go, &s(&["mod", "tidy"])));
    assert!(should_bypass(TargetTool::Go, &s(&["get", "pkg"])));
    assert!(should_bypass(TargetTool::Go, &s(&["--help"])));

    assert_eq!(
        select_pipeline(TargetTool::Go, &s(&["test"]), b"ok  \tpkg\t0.01s"),
        Pipeline::Go
    );
    assert_eq!(
        rewrite_command("go test -v ./...").as_deref(),
        Some("tkr go test -v ./...")
    );
    assert_eq!(rewrite_command("go run main.go"), None);
}

#[test]
fn pytool_allowlists_bypasses_and_hook_rewriting() {
    // ruff
    assert!(!should_bypass(TargetTool::Ruff, &s(&["check", "."])));
    assert!(!should_bypass(
        TargetTool::Ruff,
        &s(&["format", "--check", "."])
    ));
    assert!(should_bypass(TargetTool::Ruff, &s(&["format", "."])));
    assert!(should_bypass(
        TargetTool::Ruff,
        &s(&["check", "--fix", "."])
    ));
    assert!(should_bypass(
        TargetTool::Ruff,
        &s(&["check", "--output-format=json", "."])
    ));
    assert!(should_bypass(
        TargetTool::Ruff,
        &s(&["check", "--watch", "."])
    ));
    assert!(should_bypass(TargetTool::Ruff, &s(&["--help"])));
    assert_eq!(
        select_pipeline(TargetTool::Ruff, &s(&["check", "."]), b""),
        Pipeline::PyTool
    );
    assert_eq!(
        tokrim::hook::rewrite_command("ruff check ."),
        Some("tkr ruff check .".to_string())
    );
    assert_eq!(tokrim::hook::rewrite_command("ruff check --fix ."), None);

    // mypy
    assert!(!should_bypass(TargetTool::Mypy, &s(&["app.py"])));
    assert!(should_bypass(
        TargetTool::Mypy,
        &s(&["--output=json", "app.py"])
    ));
    assert!(should_bypass(
        TargetTool::Mypy,
        &s(&["--junit-xml", "out.xml", "app.py"])
    ));
    assert!(should_bypass(TargetTool::Mypy, &s(&["--version"])));
    assert_eq!(
        select_pipeline(TargetTool::Mypy, &s(&["app.py"]), b""),
        Pipeline::PyTool
    );
    assert_eq!(
        tokrim::hook::rewrite_command("mypy src/"),
        Some("tkr mypy src/".to_string())
    );

    // pip / pip3
    assert!(!should_bypass(TargetTool::Pip, &s(&["list"])));
    assert!(!should_bypass(TargetTool::Pip, &s(&["list", "--outdated"])));
    assert!(!should_bypass(
        TargetTool::Pip,
        &s(&["install", "requests"])
    ));
    assert!(should_bypass(
        TargetTool::Pip,
        &s(&["list", "--format=json"])
    ));
    assert!(should_bypass(
        TargetTool::Pip,
        &s(&["uninstall", "requests"])
    ));
    assert!(should_bypass(
        TargetTool::Pip,
        &s(&["install", "-q", "requests"])
    ));
    assert_eq!(
        tokrim::hook::rewrite_command("pip3 list"),
        Some("tkr pip3 list".to_string())
    );
    assert_eq!(
        tokrim::hook::rewrite_command("pip list --format=json"),
        None
    );

    // uv
    assert!(!should_bypass(TargetTool::Uv, &s(&["sync"])));
    assert!(!should_bypass(TargetTool::Uv, &s(&["pip", "list"])));
    assert!(!should_bypass(
        TargetTool::Uv,
        &s(&["pip", "install", "ruff"])
    ));
    assert!(!should_bypass(TargetTool::Uv, &s(&["pip", "check"])));
    assert!(should_bypass(TargetTool::Uv, &s(&["run", "pytest"])));
    assert!(should_bypass(
        TargetTool::Uv,
        &s(&["pip", "list", "--format=json"])
    ));
    assert!(should_bypass(TargetTool::Uv, &s(&["venv"])));
    assert_eq!(
        tokrim::hook::rewrite_command("uv sync"),
        Some("tkr uv sync".to_string())
    );
    assert_eq!(tokrim::hook::rewrite_command("uv run python app.py"), None);
}
