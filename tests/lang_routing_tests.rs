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

#[test]
fn infra_cloud_and_build_allowlists_bypasses_and_hooks() {
    // golangci-lint
    assert!(!should_bypass(TargetTool::GolangciLint, &s(&["run"])));
    assert!(!should_bypass(TargetTool::GolangciLint, &s(&[])));
    assert!(should_bypass(
        TargetTool::GolangciLint,
        &s(&["run", "--fix"])
    ));
    assert!(should_bypass(
        TargetTool::GolangciLint,
        &s(&["run", "--out-format=json"])
    ));
    assert_eq!(
        select_pipeline(TargetTool::GolangciLint, &s(&["run"]), b""),
        Pipeline::Infra
    );
    assert_eq!(
        tokrim::hook::rewrite_command("golangci-lint run ./..."),
        Some("tkr golangci-lint run ./...".to_string())
    );

    // terraform / tofu
    assert!(!should_bypass(TargetTool::Terraform, &s(&["plan"])));
    assert!(!should_bypass(TargetTool::Tofu, &s(&["validate"])));
    assert!(should_bypass(TargetTool::Terraform, &s(&["apply"])));
    assert!(should_bypass(TargetTool::Terraform, &s(&["plan", "-json"])));
    assert!(should_bypass(
        TargetTool::Terraform,
        &s(&["plan", "-out=tfplan"])
    ));
    assert_eq!(
        tokrim::hook::rewrite_command("terraform plan"),
        Some("tkr terraform plan".to_string())
    );
    assert_eq!(tokrim::hook::rewrite_command("terraform apply"), None);

    // aws / gcloud / az (read-only JSON)
    assert!(!should_bypass(
        TargetTool::Aws,
        &s(&["ec2", "describe-instances"])
    ));
    assert!(!should_bypass(TargetTool::Aws, &s(&["s3", "ls"])));
    assert!(should_bypass(
        TargetTool::Aws,
        &s(&["ec2", "terminate-instances"])
    ));
    assert!(should_bypass(
        TargetTool::Aws,
        &s(&["ec2", "describe-instances", "--query", "x"])
    ));
    assert!(!should_bypass(
        TargetTool::Gcloud,
        &s(&["compute", "instances", "list", "--format=json"])
    ));
    assert!(should_bypass(
        TargetTool::Gcloud,
        &s(&["compute", "instances", "list"])
    ));
    assert!(!should_bypass(TargetTool::Az, &s(&["vm", "list"])));
    assert!(should_bypass(TargetTool::Az, &s(&["vm", "delete"])));
    assert!(should_bypass(
        TargetTool::Az,
        &s(&["vm", "list", "-o", "table"])
    ));

    // mvn / gradle / ctest / make / ninja
    assert!(!should_bypass(TargetTool::Mvn, &s(&["test"])));
    assert!(should_bypass(TargetTool::Mvn, &s(&["deploy"])));
    assert!(!should_bypass(TargetTool::Gradle, &s(&["check"])));
    assert!(should_bypass(TargetTool::Gradle, &s(&["publish"])));
    assert!(!should_bypass(
        TargetTool::Ctest,
        &s(&["--output-on-failure"])
    ));
    assert!(!should_bypass(TargetTool::Ctest, &s(&["-V"])));
    assert!(should_bypass(TargetTool::Ctest, &s(&["-N"])));
    assert!(should_bypass(TargetTool::Ctest, &s(&["--version"])));
    assert!(!should_bypass(TargetTool::Make, &s(&["-j8"])));
    assert!(should_bypass(TargetTool::Make, &s(&["install"])));
    assert!(!should_bypass(TargetTool::Ninja, &s(&["-C", "build"])));
    assert!(should_bypass(TargetTool::Ninja, &s(&["install"])));
    assert_eq!(
        select_pipeline(TargetTool::Ctest, &s(&["--output-on-failure"]), b""),
        Pipeline::Build
    );
    assert_eq!(
        tokrim::hook::rewrite_command("ninja -C build"),
        Some("tkr ninja -C build".to_string())
    );
}

#[test]
fn oxlint_oxfmt_bunx_playwright_and_android_gradle_routing() {
    use tokrim::hook::rewrite_command;

    // oxlint
    assert!(!should_bypass(TargetTool::Oxlint, &s(&[])));
    assert!(!should_bypass(TargetTool::Oxlint, &s(&["--type-aware"])));
    assert!(!should_bypass(
        TargetTool::Oxlint,
        &s(&["--type-aware", "src/"])
    ));
    assert!(should_bypass(TargetTool::Oxlint, &s(&["--fix"])));
    assert!(should_bypass(
        TargetTool::Oxlint,
        &s(&["--fix-dangerously"])
    ));
    assert!(should_bypass(TargetTool::Oxlint, &s(&["--format=json"])));
    assert!(should_bypass(TargetTool::Oxlint, &s(&["-f", "sarif"])));
    assert!(should_bypass(TargetTool::Oxlint, &s(&["-fjson"])));
    assert!(should_bypass(TargetTool::Oxlint, &s(&["--format=agent"])));
    assert!(should_bypass(TargetTool::Oxlint, &s(&["--init"])));
    assert!(should_bypass(TargetTool::Oxlint, &s(&["--version"])));
    assert_eq!(
        select_pipeline(TargetTool::Oxlint, &s(&["--type-aware"]), b""),
        Pipeline::JsDiag
    );
    assert_eq!(
        rewrite_command("oxlint --type-aware src/").as_deref(),
        Some("tkr oxlint --type-aware src/")
    );
    assert_eq!(rewrite_command("oxlint --fix"), None);

    // oxfmt (read-only only; default without flags is --write)
    assert!(should_bypass(TargetTool::Oxfmt, &s(&[])));
    assert!(should_bypass(TargetTool::Oxfmt, &s(&["--write"])));
    assert!(should_bypass(
        TargetTool::Oxfmt,
        &s(&["--check", "--write"])
    ));
    assert!(should_bypass(
        TargetTool::Oxfmt,
        &s(&["--check", "--stdin-filepath=a.ts"])
    ));
    assert!(!should_bypass(TargetTool::Oxfmt, &s(&["--check"])));
    assert!(!should_bypass(
        TargetTool::Oxfmt,
        &s(&["--list-different", "src/"])
    ));
    assert_eq!(
        select_pipeline(TargetTool::Oxfmt, &s(&["--check"]), b""),
        Pipeline::JsDiag
    );
    assert_eq!(
        rewrite_command("oxfmt --check").as_deref(),
        Some("tkr oxfmt --check")
    );
    assert_eq!(rewrite_command("oxfmt src/"), None);

    // playwright (read-only non-interactive `test` only)
    assert!(!should_bypass(TargetTool::Playwright, &s(&["test"])));
    assert!(!should_bypass(
        TargetTool::Playwright,
        &s(&["test", "--reporter=list", "e2e/auth.spec.ts"])
    ));
    assert!(should_bypass(TargetTool::Playwright, &s(&["install"])));
    assert!(should_bypass(TargetTool::Playwright, &s(&["codegen"])));
    assert!(should_bypass(TargetTool::Playwright, &s(&["test", "--ui"])));
    assert!(should_bypass(
        TargetTool::Playwright,
        &s(&["test", "--debug"])
    ));
    assert!(should_bypass(
        TargetTool::Playwright,
        &s(&["test", "--headed"])
    ));
    assert!(should_bypass(
        TargetTool::Playwright,
        &s(&["test", "--list"])
    ));
    assert!(should_bypass(
        TargetTool::Playwright,
        &s(&["test", "--reporter=json"])
    ));
    assert!(should_bypass(
        TargetTool::Playwright,
        &s(&["test", "--reporter", "html"])
    ));
    assert_eq!(
        select_pipeline(TargetTool::Playwright, &s(&["test"]), b""),
        Pipeline::JsTest
    );
    assert_eq!(
        rewrite_command("playwright test").as_deref(),
        Some("tkr playwright test")
    );
    assert_eq!(rewrite_command("playwright test --ui"), None);

    // bunx / npx delegation to new tools
    assert!(!should_bypass(TargetTool::Bunx, &s(&["oxlint"])));
    assert!(!should_bypass(TargetTool::Bunx, &s(&["oxfmt", "--check"])));
    assert!(!should_bypass(TargetTool::Bunx, &s(&["tsc", "--noEmit"])));
    assert!(!should_bypass(
        TargetTool::Bunx,
        &s(&["playwright", "test"])
    ));
    assert!(should_bypass(TargetTool::Bunx, &s(&["oxlint", "--fix"])));
    assert!(should_bypass(TargetTool::Bunx, &s(&["oxfmt"])));
    assert!(should_bypass(
        TargetTool::Bunx,
        &s(&["drizzle-kit", "push"])
    ));
    assert!(!should_bypass(TargetTool::Npx, &s(&["oxlint"])));
    assert!(!should_bypass(TargetTool::Npx, &s(&["oxfmt", "--check"])));
    assert!(!should_bypass(TargetTool::Npx, &s(&["playwright", "test"])));
    assert_eq!(
        select_pipeline(TargetTool::Bunx, &s(&["oxlint"]), b""),
        Pipeline::JsPkg
    );
    assert_eq!(
        rewrite_command("bunx oxlint --type-aware").as_deref(),
        Some("tkr bunx oxlint --type-aware")
    );
    assert_eq!(rewrite_command("bunx drizzle-kit push"), None);

    // Android Gradle tasks (with and without `:module:` prefix)
    for args in [
        vec!["testDebugUnitTest"],
        vec![":app:testDebugUnitTest"],
        vec!["testReleaseUnitTest"],
        vec!["assembleDebug"],
        vec!["assembleRelease"],
        vec![":app:assembleDebug"],
        vec!["compileDebugKotlin"],
        vec!["lintDebug"],
    ] {
        assert!(
            !should_bypass(TargetTool::Gradle, &s(&args)),
            "expected Android gradle task allowlisted: {:?}",
            args
        );
    }
    assert!(should_bypass(
        TargetTool::Gradle,
        &s(&[":app:publishRelease"])
    ));
    assert!(should_bypass(TargetTool::Gradle, &s(&["publish"])));
    assert_eq!(
        rewrite_command("./gradlew testDebugUnitTest").as_deref(),
        Some("tkr ./gradlew testDebugUnitTest")
    );
}
