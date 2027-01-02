use tokrim::transformer::{TransformContext, Transformer};

fn s(slice: &[&str]) -> Vec<String> {
    slice.iter().map(|v| (*v).to_string()).collect()
}

#[test]
fn pytest_passing_run_collapses_to_summary_line() {
    use tokrim::transformer::pytest::PytestTransformer;

    let raw = "\
============================= test session starts ==============================\n\
platform linux -- Python 3.15.2, pytest-9.2.0, pluggy-1.7.0\n\
cachedir: .pytest_cache\n\
rootdir: /tmp/app\n\
collecting ... \rcollected 3 items\n\
\n\
tests/test_a.py::test_one PASSED                                         [ 33%]\n\
tests/test_a.py::test_two PASSED                                         [ 66%]\n\
tests/test_a.py::test_skip SKIPPED (win only)                            [100%]\n\
\n\
=============================== warnings summary ===============================\n\
tests/test_a.py::test_one\n\
  /tmp/app/tests/test_a.py:4: DeprecationWarning: old api\n\
    warnings.warn('old api')\n\
-- Docs: https://docs.pytest.org/en/stable/how-to/capture-warnings.html\n\
=================== 2 passed, 1 skipped, 1 warning in 0.08s ====================\n";
    let ctx = TransformContext {
        tool: "pytest",
        args: &s(&["-v"]),
    };
    let res = PytestTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("platform linux"));
    assert!(!out.contains("test_one PASSED"));
    assert!(!out.contains("docs.pytest.org"));
    assert!(out.contains("2 passed, 1 skipped, 1 warning in 0.08s"));
    assert!(out.contains("DeprecationWarning: old api"));
}

#[test]
fn pytest_failing_run_keeps_all_errors_diffs_and_captured_stdout() {
    use tokrim::transformer::pytest::PytestTransformer;

    let raw = "\
============================= test session starts ==============================\n\
platform linux -- Python 3.15.2, pytest-9.2.0, pluggy-1.7.0\n\
rootdir: /tmp/app\n\
collected 3 items\n\
\n\
tests/test_fail.py::test_ok PASSED                                       [ 33%]\n\
tests/test_fail.py::test_add FAILED                                      [ 66%]\n\
tests/test_fail.py::test_err ERROR                                       [100%]\n\
\n\
==================================== ERRORS ====================================\n\
______________________ ERROR at setup of test_err ______________________________\n\
    raise RuntimeError(\"db connection refused\")\n\
E   RuntimeError: db connection refused\n\
=================================== FAILURES ===================================\n\
___________________________________ test_add ___________________________________\n\
    print(\"debug before assert\")\n\
>   assert 2 + 2 == 5\n\
E   AssertionError: assert 4 == 5\n\
----------------------------- Captured stdout call -----------------------------\n\
debug before assert\n\
=========================== short test summary info ============================\n\
FAILED tests/test_fail.py::test_add - AssertionError: assert 4 == 5\n\
ERROR tests/test_fail.py::test_err - RuntimeError: db connection refused\n\
==================== 1 failed, 1 passed, 1 error in 0.07s ======================\n";
    let ctx = TransformContext {
        tool: "pytest",
        args: &s(&["-v"]),
    };
    let res = PytestTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("platform linux"));
    assert!(!out.contains("test_ok PASSED"));
    assert!(out.contains("=== ERRORS ==="));
    assert!(out.contains("db connection refused"));
    assert!(out.contains("=== FAILURES ==="));
    assert!(out.contains("debug before assert"));
    assert!(out.contains("AssertionError: assert 4 == 5"));
    assert!(out.contains("[test_add]"));
    assert!(out.contains("1 failed, 1 passed, 1 error in 0.07s"));
}

#[test]
fn cargo_transformer_strips_progress_and_dedups_warnings_keeping_errors() {
    use tokrim::transformer::cargo::CargoTransformer;

    let raw = "\
   Compiling libc v0.2.155\n\
   Compiling memchr v2.7.4\n\
   Checking tokrim v1.0.1 (/home/dev/projects/dens)\n\
warning: unused variable: `x`\n\
  --> src/lib.rs:10:9\n\
   |\n\
10 |     let x = 1;\n\
   |         ^ help: if this is intentional, prefix it with an underscore: `_x`\n\
\n\
warning: unused variable: `x`\n\
  --> src/lib.rs:10:9\n\
   |\n\
10 |     let x = 1;\n\
   |         ^ help: if this is intentional, prefix it with an underscore: `_x`\n\
\n\
error[E0308]: mismatched types\n\
  --> src/lib.rs:20:5\n\
   |\n\
20 |     \"hello\"\n\
   |     ^^^^^^^ expected `usize`, found `&str`\n\
\n\
warning: `tokrim` (lib) generated 2 warnings\n\
error: could not compile `tokrim` (lib) due to 1 previous error; 2 warnings emitted\n";

    let ctx = TransformContext {
        tool: "cargo",
        args: &s(&["check"]),
    };
    let res = CargoTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("Compiling libc"));
    assert!(!out.contains("Checking tokrim"));
    assert!(out.contains("warning: unused variable: `x` (x2)"));
    assert!(out.contains("error[E0308]: mismatched types"));
    assert!(out.contains("expected `usize`, found `&str`"));
    assert!(out.contains("could not compile `tokrim`"));
}

#[test]
fn cargo_transformer_collapses_passing_tests_and_preserves_failures() {
    use tokrim::transformer::cargo::CargoTransformer;

    let raw = "\
running 0 tests\n\
\n\
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n\
\n\
running 3 tests\n\
test alpha ... ok\n\
test beta ... ignored\n\
test gamma ... FAILED\n\
\n\
failures:\n\
\n\
---- gamma stdout ----\n\
thread 'gamma' panicked at src/lib.rs:42:9:\n\
assertion `left == right` failed\n\
  left: 1\n\
 right: 2\n\
\n\
failures:\n\
    gamma\n\
\n\
test result: FAILED. 1 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s\n";

    let ctx = TransformContext {
        tool: "cargo",
        args: &s(&["test"]),
    };
    let res = CargoTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("running 0 tests"));
    assert!(!out.contains("test alpha ... ok"));
    assert!(!out.contains("test beta ... ignored"));
    assert!(out.contains("test gamma ... FAILED"));
    assert!(out.contains("assertion `left == right` failed"));
    assert!(out.contains("test result: FAILED. 1 passed; 1 failed; 1 ignored"));
}

#[test]
fn cargo_transformer_summarizes_fmt_check_diffs_per_file() {
    use tokrim::transformer::cargo::CargoTransformer;

    let raw = "\
Diff in /repo/src/a.rs:10:\n\
-fn a(x: i32) {}\n\
+fn a(\n\
+    x: i32,\n\
+) {}\n\
Diff in /repo/src/a.rs:25:\n\
-let y = 1;\n\
+let y = 2;\n\
Diff in /repo/src/b.rs:7:\n\
-let z = 3;\n\
+let z = 4;\n";

    let ctx = TransformContext {
        tool: "cargo",
        args: &s(&["fmt", "--all", "--", "--check"]),
    };
    let res = CargoTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.contains("cargo fmt --check: 2 file(s), 3 diff hunk(s)"));
    assert!(out.contains("/repo/src/a.rs (2 hunks, lines 10, 25)"));
    assert!(out.contains("/repo/src/b.rs (1 hunk, lines 7)"));
}

#[test]
fn jstest_transformer_compacts_bun_and_node_test_output_keeping_failures() {
    use tokrim::transformer::jstest::JsTestTransformer;

    let bun_raw = "\
bun test v1.3.14 (0d9b296a)\n\
\n\
test/fail.test.js:\n\
(pass) bun passes one [0.11ms]\n\
debug before assert\n\
6 |   expect(2 + 2).toBe(5);\n\
                    ^\n\
error: expect(received).toBe(expected)\n\
Expected: 5\n\
Received: 4\n\
      at <anonymous> (/tmp/fail.test.js:6:17)\n\
✗ bun adds numbers [2.08ms]\n\
\n\
 1 pass\n\
 1 fail\n\
 1 expect() calls\n\
Ran 2 tests across 1 file. [20.00ms]\n";

    let bun_res = JsTestTransformer.transform(
        bun_raw.as_bytes(),
        &TransformContext {
            tool: "bun",
            args: &s(&["test"]),
        },
    );
    let bun_out = String::from_utf8(bun_res.output).unwrap();
    assert!(bun_res.compacted);
    assert!(!bun_out.contains("bun test v1.3.14"));
    assert!(!bun_out.contains("(pass) bun passes one"));
    assert!(!bun_out.contains("expect() calls"));
    assert!(bun_out.contains("debug before assert"));
    assert!(bun_out.contains("Expected: 5"));
    assert!(bun_out.contains("✗ bun adds numbers"));
    assert!(bun_out.contains("Ran 2 tests across 1 file."));

    let node_raw = "\
debug before assert\n\
✔ passes one (1.45ms)\n\
✖ adds numbers (2.47ms)\n\
ℹ tests 2\n\
ℹ suites 0\n\
ℹ pass 1\n\
ℹ fail 1\n\
ℹ cancelled 0\n\
ℹ skipped 0\n\
ℹ todo 0\n\
ℹ duration_ms 105.28\n\
\n\
✖ failing tests:\n\
\n\
test at file:///tmp/fail.test.mjs:5:1\n\
✖ adds numbers (2.47ms)\n\
  AssertionError [ERR_ASSERTION]: 4 !== 5\n\
      at TestContext.<anonymous> (file:///tmp/fail.test.mjs:7:10)\n\
      at Test.run (node:internal/test_runner/test:1325:25)\n\
      at Test.runInAsyncScope (node:async_hooks:227:14)\n";

    let node_res = JsTestTransformer.transform(
        node_raw.as_bytes(),
        &TransformContext {
            tool: "node",
            args: &s(&["--test"]),
        },
    );
    let node_out = String::from_utf8(node_res.output).unwrap();
    assert!(node_res.compacted);
    assert!(!node_out.contains("✔ passes one"));
    assert!(!node_out.contains("node:internal/test_runner"));
    assert!(!node_out.contains("node:async_hooks"));
    assert!(node_out.contains("tests 2: 1 pass, 1 fail (105ms)"));
    assert!(node_out.contains("debug before assert"));
    assert!(node_out.contains("AssertionError [ERR_ASSERTION]: 4 !== 5"));
    assert!(node_out.contains("file:///tmp/fail.test.mjs:7:10"));
}

#[test]
fn jsdiag_transformer_compacts_tsc_eslint_biome_and_prettier() {
    use tokrim::transformer::jsdiag::JsDiagTransformer;

    let tsc_raw = "src/a.ts(10,5): error TS2322: Type 'string' is not assignable to type 'number'.\n  Types of property 'id' are incompatible.\n    Type 'string' is not assignable to type 'number'.\nsrc/a.ts(14,5): error TS2322: Type 'string' is not assignable to type 'number'.\n  Types of property 'id' are incompatible.\n    Type 'string' is not assignable to type 'number'.\nsrc/b.ts(22,3): error TS2345: Argument of type 'null' is not assignable to parameter.\n\nFound 3 errors in 2 files.\n";
    let tsc_res = JsDiagTransformer.transform(
        tsc_raw.as_bytes(),
        &TransformContext {
            tool: "tsc",
            args: &s(&["--noEmit"]),
        },
    );
    let tsc_out = String::from_utf8(tsc_res.output).unwrap();
    assert!(tsc_res.compacted);
    assert!(tsc_out.contains("src/a.ts error TS2322 (x2, lines 10, 14):"));
    assert!(tsc_out.contains("Types of property 'id' are incompatible."));
    assert!(tsc_out.contains("src/b.ts:22 error TS2345"));
    assert!(tsc_out.contains("tsc: 3 error(s) [TS2322 x2, TS2345]"));

    let prettier_raw = "Checking formatting...\nsrc/a.ts[warn] src/a.ts\nsrc/b.ts[warn] src/b.ts\n[warn] Code style issues found in 2 files. Run Prettier with --write to fix.\n";
    let pr_res = JsDiagTransformer.transform(
        prettier_raw.as_bytes(),
        &TransformContext {
            tool: "prettier",
            args: &s(&["--check", "."]),
        },
    );
    let pr_out = String::from_utf8(pr_res.output).unwrap();
    assert!(pr_res.compacted);
    assert!(pr_out.contains("prettier --check: 2 file(s) need formatting"));
    assert!(pr_out.contains("src/a.ts"));
    assert!(pr_out.contains("src/b.ts"));
    assert!(!pr_out.contains("Checking formatting..."));

    let eslint_raw = "/repo/src/a.ts\n  10:5  error  'x' is unused  no-unused-vars\n  12:5  error  'y' is unused  no-unused-vars\n\n✖ 2 problems (2 errors, 0 warnings)\n";
    let es_res = JsDiagTransformer.transform(
        eslint_raw.as_bytes(),
        &TransformContext {
            tool: "eslint",
            args: &s(&["src/"]),
        },
    );
    let es_out = String::from_utf8(es_res.output).unwrap();
    assert!(es_res.compacted);
    assert!(es_out.contains("no-unused-vars (x2, lines 10, 12):"));
    assert!(es_out.contains("✖ 2 problems"));

    let biome_raw = "src/a.js:1:1 lint/style/useConst  FIXABLE  ━━━\n  ! This let declares a variable that is only assigned once.\n  > 1 │ let a = 1\n  i Safe fix: Use const instead.\nsrc/a.js:3:1 lint/style/useConst  FIXABLE  ━━━\n  ! This let declares a variable that is only assigned once.\nChecked 1 file in 2ms.\n";
    let bm_res = JsDiagTransformer.transform(
        biome_raw.as_bytes(),
        &TransformContext {
            tool: "biome",
            args: &s(&["check", "src/"]),
        },
    );
    let bm_out = String::from_utf8(bm_res.output).unwrap();
    assert!(bm_res.compacted);
    assert!(bm_out.contains("src/a.js lint/style/useConst (x2, lines 1, 3) [fixable]"));
    assert!(bm_out.contains("Safe fix: Use const instead."));
    assert!(!bm_out.contains("│"));
}

#[test]
fn jspkg_transformer_delegates_tests_strips_funding_and_collapses_bundlers() {
    use tokrim::transformer::jspkg::JsPkgTransformer;

    // 1. npm test delegates to JsTestTransformer (node --test)
    let npm_test_raw = "> app@1.0.0 test\n> node --test\n\n✔ case 1 (1.1ms)\n✔ case 2 (0.2ms)\nℹ tests 2\nℹ suites 0\nℹ pass 2\nℹ fail 0\nℹ cancelled 0\nℹ skipped 0\nℹ todo 0\nℹ duration_ms 40.5\n";
    let nt_res = JsPkgTransformer.transform(
        npm_test_raw.as_bytes(),
        &TransformContext {
            tool: "npm",
            args: &s(&["test"]),
        },
    );
    let nt_out = String::from_utf8(nt_res.output).unwrap();
    assert!(nt_res.compacted);
    assert!(!nt_out.contains("✔ case 1"));
    assert!(nt_out.contains("tests 2: 2 pass (40ms)") || nt_out.contains("tests 2: 2 pass (41ms)"));

    // 2. npm install drops funding notices and keeps ERESOLVE conflicts
    let install_raw = "up to date in 228ms\n\n25 packages are looking for funding\n  run `npm fund` for details\nnpm error code ERESOLVE\nnpm error ERESOLVE unable to resolve dependency tree\n";
    let in_res = JsPkgTransformer.transform(
        install_raw.as_bytes(),
        &TransformContext {
            tool: "npm",
            args: &s(&["install"]),
        },
    );
    let in_out = String::from_utf8(in_res.output).unwrap();
    assert!(in_res.compacted);
    assert!(!in_out.contains("looking for funding"));
    assert!(!in_out.contains("npm fund"));
    assert!(in_out.contains("ERESOLVE unable to resolve dependency tree"));

    // 3. vite build collapses >4 hashed chunk rows while keeping index.html, largest, warning, and time
    let vite_raw = "vite v8.4.4 building client environment for production...\n✓ 14 modules transformed.\nrendering chunks (1)...\ncomputing gzip size...\ndist/index.html                  0.13 kB │ gzip: 0.13 kB\ndist/assets/chunk_1-a.js         0.04 kB │ gzip: 0.06 kB\ndist/assets/chunk_2-b.js         0.04 kB │ gzip: 0.06 kB\ndist/assets/chunk_3-c.js         0.04 kB │ gzip: 0.06 kB\ndist/assets/chunk_4-d.js         0.04 kB │ gzip: 0.06 kB\ndist/assets/index-big.js         3.10 kB │ gzip: 1.41 kB\n\n[INEFFECTIVE_DYNAMIC_IMPORT] dynamic import warning\n\n✓ built in 60ms\n";
    let vb_res = JsPkgTransformer.transform(
        vite_raw.as_bytes(),
        &TransformContext {
            tool: "vite",
            args: &s(&["build"]),
        },
    );
    let vb_out = String::from_utf8(vb_res.output).unwrap();
    assert!(vb_res.compacted);
    assert!(!vb_out.contains("rendering chunks"));
    assert!(!vb_out.contains("chunk_1-a.js"));
    assert!(vb_out.contains("dist/index.html"));
    assert!(vb_out.contains("index-big.js"));
    assert!(vb_out.contains("INEFFECTIVE_DYNAMIC_IMPORT"));
    assert!(vb_out.contains("✓ built in 60ms"));

    // 4. esbuild preserves full error blocks verbatim
    let es_err = "✘ [ERROR] Could not resolve \"./missing\"\n\n    src/broken.ts:1:24:\n      1 │ import { x } from \"./missing\";\n\n1 error\n";
    let es_res = JsPkgTransformer.transform(
        es_err.as_bytes(),
        &TransformContext {
            tool: "esbuild",
            args: &s(&["src/broken.ts", "--bundle"]),
        },
    );
    let es_out = String::from_utf8(es_res.output).unwrap();
    assert!(es_out.contains("Could not resolve \"./missing\""));
    assert!(es_out.contains("src/broken.ts:1:24:"));
}

#[test]
fn go_transformer_drops_passing_logs_and_keeps_failures_and_build_errors() {
    use tokrim::transformer::go::GoTransformer;

    let raw = "\
=== RUN   TestOk\n\
    pass_test.go:6: verbose pass log 1\n\
--- PASS: TestOk (0.00s)\n\
=== RUN   TestSkip\n\
--- SKIP: TestSkip (0.00s)\n\
=== RUN   TestAdd\n\
    fail_test.go:10: debug before fail\n\
    fail_test.go:12: got 4, want 5\n\
--- FAIL: TestAdd (0.00s)\n\
FAIL\n\
FAIL\texample.com/gobench/failpkg\t0.004s\n\
?\t\texample.com/gobench/notest\t[no test files]\n\
ok  \texample.com/gobench/passpkg\t0.005s\n\
# example.com/gobench/builderr\n\
builderr/bad.go:4:9: cannot use \"wrong-type\" as int\n";

    let res = GoTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "go",
            args: &s(&["test", "-v", "./..."]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("verbose pass log 1"));
    assert!(!out.contains("TestOk"));
    assert!(!out.contains("[no test files]"));
    assert!(out.contains("debug before fail"));
    assert!(out.contains("got 4, want 5"));
    assert!(out.contains("FAIL TestAdd"));
    assert!(
        out.find("FAIL TestAdd").unwrap() < out.find("debug before fail").unwrap(),
        "FAIL header must appear before its failure logs"
    );
    assert!(out.contains("FAIL failpkg\n"));
    assert!(out.contains("builderr/bad.go:4:9: cannot use \"wrong-type\" as int"));
    assert!(
        out.contains("summary: 1 passed, 1 failed, 1 skipped, 1 pkg ok, 1 no-test, 1 pkg failed")
    );
}

#[test]
fn go_transformer_groups_repeated_vet_and_build_diagnostics() {
    use tokrim::transformer::go::GoTransformer;

    let raw = "\
# example.com/app/vetpkg\n\
vetpkg/a.go:6:22: fmt.Sprintf format %d has arg of wrong type string\n\
vetpkg/a.go:10:22: fmt.Sprintf format %d has arg of wrong type string\n\
vetpkg/a.go:14:22: fmt.Sprintf format %d has arg of wrong type string\n\
vetpkg/b.go:3:5: unreachable code\n\
FAIL\texample.com/app/vetpkg [build failed]\n\
FAIL\texample.com/app/other [setup failed]\n";

    let res = GoTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "go",
            args: &s(&["vet", "./..."]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("# example.com/app/vetpkg"));
    assert!(!out.contains("FAIL vetpkg [build failed]"));
    assert!(out.contains("FAIL other [setup failed]"));
    assert!(out.contains("vetpkg/a.go (x3, lines 6, 10, 14): fmt.Sprintf format %d"));
    assert!(out.contains("vetpkg/b.go:3:5: unreachable code"));
}

#[test]
fn pytool_compacts_ruff_check_and_format_check() {
    use tokrim::transformer::pytool::PyToolTransformer;

    let raw = "\
I001 [*] Import block is un-sorted or un-formatted\n\
 --> app.py:1:1\n\
  |\n\
1 | import sys\n\
2 | import os\n\
  |\n\
help: Organize imports\n\
  |\n\
  - import sys\n\
1 | import os\n\
  |\n\
\n\
F401 [*] `os` imported but unused\n\
 --> app.py:1:8\n\
  |\n\
1 | import os\n\
  |        ^^\n\
\n\
F401 [*] `sys` imported but unused\n\
 --> app.py:2:8\n\
  |\n\
2 | import sys\n\
  |        ^^^\n\
\n\
Found 3 errors.\n\
[*] 3 fixable with the `--fix` option.\n";

    let res = PyToolTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "ruff",
            args: &s(&["check", "."]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.contains("app.py:"));
    assert!(out.contains("I001 [*] (line 1): Import block is un-sorted or un-formatted"));
    assert!(out.contains("F401 [*] (x2, lines 1, 2): `os`, `sys` imported but unused"));
    assert!(!out.contains("help: Organize imports"));
    assert!(out.contains("Found 3 errors. [*] 3 fixable (--fix)."));

    let fmt_raw = "\
unformatted: File would be reformatted\n\
  --> app.py:7:1\n\
   |\n\
6  |\n\
7  +\n\
   |\n\
\n\
unformatted: File would be reformatted\n\
  --> utils.py:5:1\n\
   |\n\
4  |\n\
5  +\n\
   |\n\
2 files would be reformatted\n";
    let fmt_res = PyToolTransformer.transform(
        fmt_raw.as_bytes(),
        &TransformContext {
            tool: "ruff",
            args: &s(&["format", "--check", "."]),
        },
    );
    let fmt_out = String::from_utf8(fmt_res.output).unwrap();
    assert!(fmt_res.compacted);
    assert_eq!(fmt_out.trim(), "unformatted: app.py, utils.py (2 files)");
}

#[test]
fn pytool_compacts_mypy_pip_list_and_uv_install_noise() {
    use tokrim::transformer::pytool::PyToolTransformer;

    let mypy_raw = "\
app.py:14: error: Incompatible return value type (got \"str\", expected \"int\")  [return-value]\n\
app.py:15: error: Incompatible return value type (got \"str\", expected \"int\")  [return-value]\n\
app.py:21: error: Unsupported operand types for + (\"int\" and \"str\")  [operator]\n\
Found 3 errors in 1 file (checked 2 source files)\n";
    let mypy_res = PyToolTransformer.transform(
        mypy_raw.as_bytes(),
        &TransformContext {
            tool: "mypy",
            args: &s(&["."]),
        },
    );
    let mypy_out = String::from_utf8(mypy_res.output).unwrap();
    assert!(mypy_res.compacted);
    assert!(mypy_out.contains("app.py (x2, lines 14, 15): error: Incompatible return value type"));
    assert!(mypy_out.contains("app.py:21: error: Unsupported operand types"));
    assert!(mypy_out.contains("Found 3 errors in 1 file"));

    let pip_raw = "\
Package                  Version\n\
------------------------ -----------\n\
anyio                    4.16.0\n\
click                    8.4.2\n\
httpx                    0.28.1\n";
    let pip_res = PyToolTransformer.transform(
        pip_raw.as_bytes(),
        &TransformContext {
            tool: "pip",
            args: &s(&["list"]),
        },
    );
    let pip_out = String::from_utf8(pip_res.output).unwrap();
    assert!(pip_res.compacted);
    assert!(pip_out.contains("3 packages:\nanyio==4.16.0\nclick==8.4.2\nhttpx==0.28.1"));

    let uv_raw = "\
Using Python 3.15.2 environment at: /tmp/.venv\n\
Resolved 6 packages in 7ms\n\
Downloading mypy (14.5MiB)\n\
 Downloaded mypy\n\
warning: Failed to hardlink files; falling back to full copy. This may lead to degraded performance.\n\
         If the cache and target directories are on different filesystems, hardlinking may not be supported.\n\
         If this is intentional, set `export UV_LINK_MODE=copy` or use `--link-mode=copy` to suppress this warning.\n\
Installed 6 packages in 484ms\n\
 + mypy==2.5.0\n";
    let uv_res = PyToolTransformer.transform(
        uv_raw.as_bytes(),
        &TransformContext {
            tool: "uv",
            args: &s(&["pip", "install", "mypy"]),
        },
    );
    let uv_out = String::from_utf8(uv_res.output).unwrap();
    assert!(uv_res.compacted);
    assert!(!uv_out.contains("Downloading mypy"));
    assert!(!uv_out.contains("Failed to hardlink"));
    assert!(uv_out.contains("Installed 6 packages in 484ms"));
    assert!(uv_out.contains("+ mypy==2.5.0"));
}

#[test]
fn jspkg_delegates_biome_output_without_fixable_marker() {
    use tokrim::transformer::jspkg::JsPkgTransformer;

    let raw = "\
src/noisy.js:2:7 lint/correctness/noUnusedVariables ━━━━━━━━━━━━━━━━━━\n\
  ! This variable x is unused.\n\
\n\
src/noisy.js:5:7 lint/correctness/noUnusedVariables ━━━━━━━━━━━━━━━━━━\n\
  ! This variable x is unused.\n\
\n\
Checked 1 file in 4ms. Found 2 warnings.\n";

    let res = JsPkgTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "npx",
            args: &s(&["@biomejs/biome", "check", "src/noisy.js"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.contains("lint/correctness/noUnusedVariables"));
    assert!(out.contains("x2"));
    assert!(out.contains("Checked 1 file"));
}

#[test]
fn infra_transformer_compacts_golangci_lint_and_terraform_plan() {
    use tokrim::transformer::infra::InfraTransformer;

    let lint_raw = "\
pkg/a.go:10:5: Error return value is not checked (errcheck)\n\
pkg/a.go:22:5: Error return value is not checked (errcheck)\n\
pkg/b.go:4:2: unused variable foo (unused)\n";
    let lint_res = InfraTransformer.transform(
        lint_raw.as_bytes(),
        &TransformContext {
            tool: "golangci-lint",
            args: &s(&["run"]),
        },
    );
    let lint_out = String::from_utf8(lint_res.output).unwrap();
    assert!(lint_res.compacted);
    assert!(
        lint_out
            .contains("pkg/a.go (x2, lines 10, 22): Error return value is not checked (errcheck)")
    );
    assert!(lint_out.contains("pkg/b.go:4:2: unused variable foo (unused)"));

    let tf_raw = "\
aws_vpc.main: Refreshing state... [id=vpc-123]\n\
aws_subnet.a: Refreshing state... [id=subnet-456]\n\
Terraform used the selected providers to generate the following execution plan.\n\
Resource actions are indicated with the following symbols:\n\
  ~ update in-place\n\
  # aws_instance.web will be updated in-place\n\
  ~ resource \"aws_instance\" \"web\" {\n\
        id            = \"i-abc\"\n\
        ami           = \"ami-123\"\n\
      ~ instance_type = \"t3.small\" -> \"t3.medium\"\n\
        # (10 unchanged attributes hidden)\n\
    }\n\
Plan: 0 to add, 1 to change, 0 to destroy.\n\
╷\n\
│ Warning: Deprecated attribute\n\
╵\n";
    let tf_res = InfraTransformer.transform(
        tf_raw.as_bytes(),
        &TransformContext {
            tool: "terraform",
            args: &s(&["plan"]),
        },
    );
    let tf_out = String::from_utf8(tf_res.output).unwrap();
    assert!(tf_res.compacted);
    assert!(!tf_out.contains("Refreshing state"));
    assert!(!tf_out.contains("ami-123"));
    assert!(tf_out.contains("# aws_instance.web will be updated in-place"));
    assert!(tf_out.contains("~ instance_type = \"t3.small\" -> \"t3.medium\""));
    assert!(tf_out.contains("Plan: 0 to add, 1 to change, 0 to destroy."));
    assert!(tf_out.contains("Warning: Deprecated attribute"));
}

#[test]
fn build_transformer_compacts_ctest_ninja_and_jvm_output() {
    use tokrim::transformer::build::BuildTransformer;

    let ctest_raw = "\
Test project /tmp/cpp-bench/build\n\
      Start  1: pass_1\n\
 1/2 Test  #1: pass_1 ...........................   Passed    0.00 sec\n\
      Start  2: fail_case\n\
 2/2 Test  #2: fail_case ........................***Failed    0.00 sec\n\
assertion failed: expected 42 got 7\n\
50% tests passed, 1 tests failed out of 2\n";
    let ct_res = BuildTransformer.transform(
        ctest_raw.as_bytes(),
        &TransformContext {
            tool: "ctest",
            args: &s(&["--output-on-failure"]),
        },
    );
    let ct_out = String::from_utf8(ct_res.output).unwrap();
    assert!(ct_res.compacted);
    assert!(!ct_out.contains("pass_1"));
    assert!(ct_out.contains("FAIL #26 fail_case") || ct_out.contains("FAIL #2 fail_case"));
    assert!(ct_out.contains("assertion failed: expected 42 got 7"));
    assert!(ct_out.contains("ctest: 1 passed, 1 failed"));

    let ninja_raw = "\
ninja: Entering directory `build'\n\
[1/4] Building C object ok.c.o\n\
ok.c: In function ‘main’:\n\
ok.c:2:34: warning: unused variable ‘u’ [-Wunused-variable]\n\
    2 | int main(void) { int u=1; }\n\
      |                      ^\n\
ok.c:5:34: warning: unused variable ‘u’ [-Wunused-variable]\n\
[2/4] Linking C executable app\n\
ok.c:9:1: error: expected ';' before '}' token\n";
    let n_res = BuildTransformer.transform(
        ninja_raw.as_bytes(),
        &TransformContext {
            tool: "ninja",
            args: &s(&["-C", "build"]),
        },
    );
    let n_out = String::from_utf8(n_res.output).unwrap();
    assert!(n_res.compacted);
    assert!(!n_out.contains("Entering directory"));
    assert!(n_out.contains("ok.c (x2, lines 2, 5): warning: unused variable"));
    assert!(n_out.contains("error: expected ';' before '}' token"));
    assert!(n_out.contains("(2 build steps)"));

    let mvn_raw = "\
[INFO] ------------------------------------------------------------------------\n\
Downloading from central: https://repo.maven.apache.org/foo.jar\n\
Downloaded from central: https://repo.maven.apache.org/foo.jar (12 KB)\n\
> Task :compileJava UP-TO-DATE\n\
[ERROR] Tests run: 10, Failures: 1, Errors: 0, Skipped: 0\n\
[INFO] BUILD FAILURE\n";
    let m_res = BuildTransformer.transform(
        mvn_raw.as_bytes(),
        &TransformContext {
            tool: "mvn",
            args: &s(&["test"]),
        },
    );
    let m_out = String::from_utf8(m_res.output).unwrap();
    assert!(m_res.compacted);
    assert!(!m_out.contains("Downloading from central"));
    assert!(!m_out.contains("UP-TO-DATE"));
    assert!(m_out.contains("[ERROR] Tests run: 10, Failures: 1"));
    assert!(m_out.contains("BUILD FAILURE"));
}

#[test]
fn infra_transformer_compacts_captured_tofu_and_golangci_fixtures() {
    use tokrim::transformer::infra::InfraTransformer;

    let tofu_raw = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/tofu_plan.txt"
    ))
    .unwrap();
    let tofu_res = InfraTransformer.transform(
        &tofu_raw,
        &TransformContext {
            tool: "tofu",
            args: &s(&["plan", "-no-color"]),
        },
    );
    let tofu_out = String::from_utf8(tofu_res.output).unwrap();
    assert!(tofu_res.compacted);
    assert!(
        tofu_out.len() * 2 < tofu_raw.len(),
        "expected >50% cut on tofu_plan.txt, got {} -> {}",
        tofu_raw.len(),
        tofu_out.len()
    );
    assert!(!tofu_out.contains("known after apply)"));
    assert!(!tofu_out.contains("Note: You didn't use the -out option"));
    assert!(tofu_out.contains("# local_file.config will be created"));
    assert!(tofu_out.contains("# null_resource.deploy will be created"));
    assert!(tofu_out.contains("Plan: 2 to add, 0 to change, 0 to destroy."));

    let gl_raw = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/golangci_lint_run.txt"
    ))
    .unwrap();
    let gl_res = InfraTransformer.transform(
        &gl_raw,
        &TransformContext {
            tool: "golangci-lint",
            args: &s(&["run"]),
        },
    );
    let gl_out = String::from_utf8(gl_res.output).unwrap();
    assert!(gl_out.contains("app.go:16:6: func `unusedHelper` is unused (unused)"));
}

#[test]
fn real_lab_fixtures_compact_without_dropping_errors() {
    use tokrim::transformer::build::BuildTransformer;
    use tokrim::transformer::pytool::PyToolTransformer;

    let base = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");

    let ctest_raw = std::fs::read(format!("{base}ctest_run.txt")).unwrap();
    let ctest_res = BuildTransformer.transform(
        &ctest_raw,
        &TransformContext {
            tool: "ctest",
            args: &s(&["--output-on-failure"]),
        },
    );
    let ctest_out = String::from_utf8(ctest_res.output).unwrap();
    assert!(ctest_res.compacted);
    assert!(ctest_out.contains("FAIL #26 fail_case"));
    assert!(ctest_out.contains("expected 42 got 7"));
    assert!(ctest_out.contains("ctest: 25 passed, 1 failed"));

    let ctest_v_raw = std::fs::read(format!("{base}ctest_verbose.txt")).unwrap();
    let ctest_v_res = BuildTransformer.transform(
        &ctest_v_raw,
        &TransformContext {
            tool: "ctest",
            args: &s(&["-V"]),
        },
    );
    let ctest_v_out = String::from_utf8(ctest_v_res.output).unwrap();
    assert!(ctest_v_res.compacted);
    assert!(ctest_v_out.len() * 10 < ctest_v_raw.len());
    assert!(ctest_v_out.contains("expected 42 got 7"));

    let ninja_raw = std::fs::read(format!("{base}ninja_build.txt")).unwrap();
    let ninja_res = BuildTransformer.transform(
        &ninja_raw,
        &TransformContext {
            tool: "ninja",
            args: &s(&["-C", "build"]),
        },
    );
    let ninja_out = String::from_utf8(ninja_res.output).unwrap();
    assert!(ninja_res.compacted);
    assert!(ninja_out.contains("unused variable"));
    assert!(ninja_out.contains("(4 build steps)"));

    let ruff_raw = std::fs::read(format!("{base}ruff_check.txt")).unwrap();
    let ruff_res = PyToolTransformer.transform(
        &ruff_raw,
        &TransformContext {
            tool: "ruff",
            args: &s(&["check", "."]),
        },
    );
    let ruff_out = String::from_utf8(ruff_res.output).unwrap();
    assert!(ruff_res.compacted);
    assert!(ruff_out.contains("F401"));

    let mypy_raw = std::fs::read(format!("{base}mypy_check.txt")).unwrap();
    let mypy_res = PyToolTransformer.transform(
        &mypy_raw,
        &TransformContext {
            tool: "mypy",
            args: &s(&["app.py"]),
        },
    );
    let mypy_out = String::from_utf8(mypy_res.output).unwrap();
    assert!(mypy_out.contains("error:"));
}

#[test]
fn jstest_strips_bun_source_snippets_and_internal_frames_keeping_errors() {
    use tokrim::transformer::jstest::JsTestTransformer;

    let raw = "\
bun test v1.3.14 (0d9b296a)\n\
debug before assert\n\
\n\
fail.test.mjs:\n\
(pass) ok case [0.84ms]\n\
2 | import assert from \"node:assert/strict\";\n\
3 | \n\
4 | test(\"ok case\", () => { assert.equal(1, 1); });\n\
             ^\n\
AssertionError: Expected values to be strictly equal:\n\
4 !== 5\n\
 generatedMessage: true,\n\
      at /tmp/jstest-sample/fail.test.mjs:7:10\n\
      at fn (node:test:215:18)\n\
(fail) failing add [0.85ms]\n\
 1 pass\n\
 1 fail\n\
Ran 2 tests across 1 file. [27.00ms]\n";

    let res = JsTestTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "bun",
            args: &s(&["test", "fail.test.mjs"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("import assert from"));
    assert!(!out.contains("generatedMessage:"));
    assert!(!out.contains("node:test:215:18"));
    assert!(out.contains("debug before assert"));
    assert!(out.contains("AssertionError: Expected values to be strictly equal:"));
    assert!(out.contains("4 !== 5"));
    assert!(out.contains("(fail) failing add"));
}

#[test]
fn audit_transformer_regressions() {
    use tokrim::transformer::build::BuildTransformer;
    use tokrim::transformer::cargo::CargoTransformer;
    use tokrim::transformer::infra::InfraTransformer;
    use tokrim::transformer::jsdiag::JsDiagTransformer;

    // 1. parse_tsc_header must not panic on numeric/non-ASCII filenames or misread line numbers.
    let tsc_raw = "2322.ts(1,1): error TS2322: Type 'string' is not assignable to type 'number'.\n\
                   é2322.ts(2,1): error TS2322: Type 'boolean' is not assignable to type 'number'.\n\
                   src/app.ts(2322,5): error TS2322: Type 'null' is not assignable.\n";
    let tsc_res = JsDiagTransformer.transform(
        tsc_raw.as_bytes(),
        &TransformContext {
            tool: "tsc",
            args: &[],
        },
    );
    let tsc_out = String::from_utf8(tsc_res.output).unwrap();
    assert!(tsc_out.contains("TS2322"));
    assert!(!tsc_out.contains("(2322"));

    // 2. cargo test output containing `Diff in ` prose must not be hijacked as cargo fmt.
    let cargo_raw = "running 1 test\n\
                     test foo ... FAILED\n\
                     failures:\n\
                     ---- foo stdout ----\n\
                     Diff in expected vs actual:\n\
                     thread 'foo' panicked at src/lib.rs:1:1\n\
                     test result: FAILED. 0 passed; 1 failed\n";
    let cargo_res = CargoTransformer.transform(
        cargo_raw.as_bytes(),
        &TransformContext {
            tool: "cargo",
            args: &s(&["test"]),
        },
    );
    let cargo_out = String::from_utf8(cargo_res.output).unwrap();
    assert!(cargo_out.contains("FAILED"));
    assert!(!cargo_out.contains("cargo fmt --check"));

    // 3. CTest must report Timeout / Exception as failures.
    let ctest_raw = " 1/2 Test  #1: ok_case .......   Passed    0.01 sec\n\
                     2/2 Test  #2: hang_case .....***Timeout   1.00 sec\n";
    let ct_res = BuildTransformer.transform(
        ctest_raw.as_bytes(),
        &TransformContext {
            tool: "ctest",
            args: &[],
        },
    );
    let ct_out = String::from_utf8(ct_res.output).unwrap();
    assert!(ct_out.contains("hang_case"));
    assert!(ct_out.contains("1 failed"));

    // 4. Terraform must keep child attributes inside added/changed nested blocks.
    let tf_nested = "  # aws_instance.web will be created\n\
                     + resource \"aws_instance\" \"web\" {\n\
                     + tags = {\n\
                           \"Environment\" = \"prod\"\n\
                           \"Owner\"       = \"platform\"\n\
                       }\n\
                     }\n\
                     Plan: 1 to add, 0 to change, 0 to destroy.\n";
    let tf_res = InfraTransformer.transform(
        tf_nested.as_bytes(),
        &TransformContext {
            tool: "terraform",
            args: &s(&["plan"]),
        },
    );
    let tf_out = String::from_utf8(tf_res.output).unwrap();
    assert!(tf_out.contains("\"Environment\" = \"prod\""));
    assert!(tf_out.contains("\"Owner\"       = \"platform\""));
}

#[test]
fn eslint_and_biome_merge_duplicate_rule_identifiers() {
    use tokrim::transformer::jsdiag::JsDiagTransformer;

    let eslint_raw = "\
/repo/src/app.ts\n\
  4:7  error  'foo' is defined but never used  no-unused-vars\n\
  7:7  error  'bar' is defined but never used  no-unused-vars\n\
  12:7  error  'baz' is defined but never used  no-unused-vars\n\
✖ 3 problems (3 errors, 0 warnings)\n";
    let res = JsDiagTransformer.transform(
        eslint_raw.as_bytes(),
        &TransformContext {
            tool: "eslint",
            args: &[],
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("'foo', 'bar', 'baz'"), "got: {out}");
}

#[test]
fn oxlint_compacts_box_drawing_groups_and_preserves_help_and_summary() {
    use tokrim::transformer::jsdiag::JsDiagTransformer;

    let raw = "\
  ✖ eslint(no-debugger): `debugger` statement is not allowed\n\
   ╭─[src/app.ts:5:1]\n\
 4 │\n\
 5 │ debugger;\n\
   · ─────────\n\
   ╰──── help: Remove the debugger statement\n\
\n\
  ✖ eslint(no-debugger): `debugger` statement is not allowed\n\
   ╭─[src/app.ts:12:3]\n\
11 │\n\
12 │ debugger;\n\
   · ─────────\n\
   ╰──── help: Remove the debugger statement\n\
\n\
  ⚠ typescript-eslint(no-floating-promises): Promises must be awaited.\n\
   ╭─[src/server.ts:22:7]\n\
21 │ async function run() {\n\
22 │   doWork();\n\
   ·   ───┬───\n\
   ·      ╰── unhandled promise\n\
   ╰──── help: Add `await` or handle rejection.\n\
\n\
Found 1 warning and 2 errors.\n\
Finished in 6ms on 2 files with 101 rules using 10 threads.\n";

    let res = JsDiagTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "oxlint",
            args: &s(&["--type-aware"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.len() < raw.len());
    assert!(!out.contains("╭─["), "box gutter should be stripped: {out}");
    assert!(
        !out.contains("─────────"),
        "underline should be stripped: {out}"
    );
    assert!(
        out.contains("err src/app.ts (x2, lines 5:1, 12:3) eslint(no-debugger)"),
        "got: {out}"
    );
    assert!(
        out.contains("help: Remove the debugger statement"),
        "got: {out}"
    );
    assert!(
        out.contains("warn src/server.ts:22:7 typescript-eslint(no-floating-promises)"),
        "got: {out}"
    );
    assert!(out.contains("Found 1 warning and 2 errors."), "got: {out}");
}

#[test]
fn oxfmt_check_compacts_clean_and_dirty_outputs() {
    use tokrim::transformer::jsdiag::JsDiagTransformer;

    let clean = "Checking formatting...\nAll matched files use the correct format.\n";
    let clean_res = JsDiagTransformer.transform(
        clean.as_bytes(),
        &TransformContext {
            tool: "oxfmt",
            args: &s(&["--check"]),
        },
    );
    assert_eq!(
        String::from_utf8(clean_res.output).unwrap(),
        "oxfmt --check: ok (all files formatted)\n"
    );

    let dirty = "\
Checking formatting...\n\
src/a.ts\n\
src/b.ts\n\
Format issues found in above 2 files.\n";
    let dirty_res = JsDiagTransformer.transform(
        dirty.as_bytes(),
        &TransformContext {
            tool: "oxfmt",
            args: &s(&["--check"]),
        },
    );
    let out = String::from_utf8(dirty_res.output).unwrap();
    assert!(dirty_res.compacted);
    assert!(
        out.contains("oxfmt --check: 2 file(s) need formatting"),
        "got: {out}"
    );
    assert!(out.contains("src/a.ts"));
    assert!(out.contains("src/b.ts"));
}

#[test]
fn playwright_test_strips_passes_and_preserves_failures_and_attachments() {
    use tokrim::transformer::jstest::JsTestTransformer;

    let raw = "\
Running 5 tests using 3 workers\n\
···F·\n\
  [1/5] chromium > checkout.spec.ts > purchase flow ............ PASSED\n\
  -  2 [chromium] › auth.spec.ts:12:5 › skipped test\n\
  1) [chromium] › cart.spec.ts:42:5 › should update quantity ───────────\n\
    Error: Timed out 5000ms waiting for expect(locator).toHaveText(expected)\n\
    Locator: locator('.cart-total-price')\n\
    Expected string: \"$45.00\"\n\
    Received string: \"$30.00\"\n\
    at cart.spec.ts:48:5\n\
    at Runner.run (/repo/node_modules/playwright-core/lib/runner.js:10:2)\n\
    Attachments:\n\
      - screenshot ── test-results/cart/test-failed-1.png\n\
  1 failed\n\
    cart.spec.ts:42:5 › should update quantity\n\
  3 passed (12.4s)\n";

    let res = JsTestTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "playwright",
            args: &s(&["test"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("···F·"), "dot grid should be stripped: {out}");
    assert!(
        !out.contains("PASSED"),
        "passing row should be stripped: {out}"
    );
    assert!(
        !out.contains("skipped test"),
        "skipped row should be stripped: {out}"
    );
    assert!(
        !out.contains("node_modules/playwright-core"),
        "internal frame should be stripped: {out}"
    );
    assert!(out.contains("cart.spec.ts:42:5"));
    assert!(out.contains("Expected string: \"$45.00\""));
    assert!(out.contains("Received string: \"$30.00\""));
    assert!(out.contains("at cart.spec.ts:48:5"));
    assert!(out.contains("test-results/cart/test-failed-1.png"));
    assert!(out.contains("1 failed"));
    assert!(out.contains("3 passed (12.4s)"));
}

#[test]
fn jspkg_delegates_oxlint_and_playwright_outputs_and_gradle_omits_skipped() {
    use tokrim::transformer::build::BuildTransformer;
    use tokrim::transformer::jspkg::JsPkgTransformer;

    let oxlint_raw = "\
  ✖ eslint(no-debugger): `debugger` statement is not allowed\n\
   ╭─[src/app.ts:5:1]\n\
 5 │ debugger;\n\
   ╰──── help: Remove it\n\
Found 0 warnings and 1 error.\n\
Finished in 4ms on 1 file.\n";
    let res = JsPkgTransformer.transform(
        oxlint_raw.as_bytes(),
        &TransformContext {
            tool: "bunx",
            args: &s(&["oxlint"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(
        out.contains("err src/app.ts:5:1 eslint(no-debugger)"),
        "got: {out}"
    );

    let gradle_raw = "\
> Task :app:preBuild UP-TO-DATE\n\
> Task :app:preDebugBuild SKIPPED\n\
> Task :app:compileDebugKotlin\n\
BUILD SUCCESSFUL in 2s\n";
    let gr = BuildTransformer.transform(
        gradle_raw.as_bytes(),
        &TransformContext {
            tool: "gradlew",
            args: &s(&["assembleDebug"]),
        },
    );
    let gout = String::from_utf8(gr.output).unwrap();
    assert!(gr.compacted);
    assert!(!gout.contains("SKIPPED"), "got: {gout}");
    assert!(!gout.contains("UP-TO-DATE"), "got: {gout}");
    assert!(gout.contains("compileDebugKotlin"));
    assert!(gout.contains("BUILD SUCCESSFUL"));
}

#[test]
fn deep_audit_transformer_regressions() {
    use tokrim::router::JsonProfile;
    use tokrim::transformer::build::BuildTransformer;
    use tokrim::transformer::go::GoTransformer;
    use tokrim::transformer::html::HtmlTransformer;
    use tokrim::transformer::jsdiag::JsDiagTransformer;
    use tokrim::transformer::json::JsonTransformer;
    use tokrim::transformer::logs::LogsTransformer;
    use tokrim::transformer::markdown::MarkdownTransformer;
    use tokrim::transformer::pytest::PytestTransformer;

    // 1. Biome `× ` error prefix (3 UTF-8 bytes) must not panic and must preserve distinct messages.
    let biome_raw = "\
src/a.ts:1:1 lint/suspicious/noExplicitAny ━━━━━━━━━━━━━━━━━━━━\n\
  × Unexpected any. Specify a different type.\n\
  i Safe fix: Use unknown.\n\
src/a.ts:5:1 lint/suspicious/noExplicitAny ━━━━━━━━━━━━━━━━━━━━\n\
  × Custom second message without quotes.\n\
Checked 1 file in 2ms.\n";
    let b_out = String::from_utf8(
        JsDiagTransformer
            .transform(
                biome_raw.as_bytes(),
                &TransformContext {
                    tool: "biome",
                    args: &s(&["check"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(b_out.contains("Unexpected any"), "{b_out}");
    assert!(b_out.contains("Custom second message"), "{b_out}");

    // 2. CTest failing test containing ` Passed ` in its name must not be counted as passed.
    let ctest_raw = " 1/1 Test  #1: My Test Passed Check ... ***Failed    0.01 sec\n";
    let ct_out = String::from_utf8(
        BuildTransformer
            .transform(
                ctest_raw.as_bytes(),
                &TransformContext {
                    tool: "ctest",
                    args: &[],
                },
            )
            .output,
    )
    .unwrap();
    assert!(ct_out.contains("FAIL #1"), "{ct_out}");

    // 3. Stray `</pre>` must not emit an unmatched code fence.
    let html_raw = "<div>stray</pre><p>important docs</p></div>";
    let h_out = String::from_utf8(
        HtmlTransformer
            .transform(
                html_raw.as_bytes(),
                &TransformContext {
                    tool: "curl",
                    args: &[],
                },
            )
            .output,
    )
    .unwrap();
    assert!(!h_out.contains("```"), "stray fence leaked: {h_out}");
    assert!(h_out.contains("important docs"));

    // 4. `markdown.rs` preserves commit SHA/URL when label is prose and compare range URLs.
    let md_raw = "<a href=\"https://github.com/o/r/commit/abc1234\">Fix auth crash</a> \
                  <a href=\"https://github.com/o/r/compare/v1.0...v1.1\">Full Changelog</a>\n";
    let m_out = String::from_utf8(
        MarkdownTransformer
            .transform(
                md_raw.as_bytes(),
                &TransformContext {
                    tool: "gh",
                    args: &s(&["release", "view"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(m_out.contains("abc1234"), "{m_out}");
    assert!(m_out.contains("v1.0...v1.1"), "{m_out}");

    // 5. GitLab discussion objects keep `"resolved": false` when `"resolvable": true`.
    let gl_disc =
        br#"{"id":"d1","resolvable":true,"resolved":false,"notes":[{"body":"fix this"}]}"#;
    let gl_out = String::from_utf8(
        JsonTransformer {
            profile: JsonProfile::GitLab,
        }
        .transform(
            gl_disc,
            &TransformContext {
                tool: "glab",
                args: &s(&["api", "projects/1/merge_requests/2/discussions"]),
            },
        )
        .output,
    )
    .unwrap();
    let gl_val: serde_json::Value = serde_json::from_str(&gl_out).unwrap();
    assert_eq!(gl_val["resolved"], false);

    // 6. Indented `t.Log("ok ...")` must not be treated as a Go package boundary.
    let go_raw = "=== RUN   TestAlpha\n    ok got response\n--- FAIL: TestAlpha (0.01s)\n    expected 1 got 2\nFAIL\tpkg/a\t0.01s\n";
    let go_out = String::from_utf8(
        GoTransformer
            .transform(
                go_raw.as_bytes(),
                &TransformContext {
                    tool: "go",
                    args: &s(&["test", "-v"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(go_out.contains("expected 1 got 2"), "{go_out}");

    // 7. Pytest `--tb=no -rN` preserves verbose FAILED lines when summary info is absent.
    let py_raw = "=== test session starts ===\ntests/test_a.py::test_boom FAILED\n=== 1 failed in 0.10s ===\n";
    let py_out = String::from_utf8(
        PytestTransformer
            .transform(
                py_raw.as_bytes(),
                &TransformContext {
                    tool: "pytest",
                    args: &s(&["-v", "--tb=no", "-rN"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(py_out.contains("test_boom FAILED"), "{py_out}");

    // 8. Drain-lite log folding preserves HTTP 500/503 and exit codes.
    let logs_raw = "\
GET /api/users/101 -> 200 (12ms)\n\
GET /api/users/102 -> 500 (15ms)\n\
GET /api/users/103 -> 503 (18ms)\n\
GET /api/users/104 -> 200 (11ms)\n";
    let l_out = String::from_utf8(
        LogsTransformer
            .transform(
                logs_raw.as_bytes(),
                &TransformContext {
                    tool: "kubectl",
                    args: &s(&["logs"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(l_out.contains("500"), "{l_out}");
    assert!(l_out.contains("503"), "{l_out}");
}
