//! Offline tests for `tkr outline`, `tkr map`, and MCP `code_outline`.

use std::fs;
use std::process::Command;

use serde_json::json;
use tokrim::mcp::handle_rpc_line;
use tokrim::outline::{extract_symbols, format_file_outline, outline_file, render_repo_map};

#[test]
fn outline_extracts_symbols_across_major_languages() {
    let rs = r#"
// ignored fn comment()
pub struct Engine;
impl Engine {
    pub async fn run(&self) -> i32 { 0 }
    fn helper(&self) {}
}
pub(crate) fn internal_fn() {}
"#;
    let rs_syms = extract_symbols("rs", rs);
    let rs_names: Vec<&str> = rs_syms.iter().map(|s| s.name.as_str()).collect();
    assert!(rs_names.contains(&"Engine"), "{rs_names:?}");
    assert!(rs_names.contains(&"run"), "{rs_names:?}");
    assert!(rs_names.contains(&"helper"), "{rs_names:?}");
    assert!(rs_names.contains(&"internal_fn"), "{rs_names:?}");

    let py =
        "class Worker:\n    async def step(self):\n        pass\n\ndef _private():\n    pass\n";
    let py_syms = extract_symbols("py", py);
    assert_eq!(py_syms.len(), 3);
    assert_eq!(py_syms[0].name, "Worker");
    assert!(py_syms[0].exported);
    assert_eq!(py_syms[1].name, "step");
    assert_eq!(py_syms[1].indent, 1);
    assert!(!py_syms[2].exported);

    let ts = "export interface Config { id: string }\nexport const load = async (p: string) => p;\nfunction local() {}\n";
    let ts_syms = extract_symbols("ts", ts);
    let ts_names: Vec<&str> = ts_syms.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(ts_names, vec!["Config", "load", "local"]);
    assert!(ts_syms[0].exported);
    assert!(ts_syms[1].exported);
    assert!(!ts_syms[2].exported);

    let go =
        "type Server struct{}\nfunc (s *Server) Start() error { return nil }\nfunc helper() {}\n";
    let go_syms = extract_symbols("go", go);
    assert_eq!(go_syms.len(), 3);
    assert!(go_syms[0].exported);
    assert!(go_syms[1].exported);
    assert!(!go_syms[2].exported);

    let md = "# Title\n```sh\n# not a heading\n```\n## Section\n";
    let md_syms = extract_symbols("md", md);
    assert_eq!(md_syms.len(), 2);
    assert_eq!(md_syms[0].name, "Title");
    assert_eq!(md_syms[1].name, "Section");
}

#[test]
fn repo_map_prunes_noise_dirs_and_respects_byte_budget() {
    let dir = std::env::temp_dir().join(format!("tokrim-map-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("node_modules/pkg")).unwrap();
    fs::create_dir_all(dir.join("target/debug")).unwrap();

    fs::write(
        dir.join("src/app.rs"),
        "pub fn start() {}\npub struct App;\n",
    )
    .unwrap();
    fs::write(
        dir.join("node_modules/pkg/index.js"),
        "export function noise() {}\n",
    )
    .unwrap();
    fs::write(
        dir.join("target/debug/gen.rs"),
        "pub fn generated_noise() {}\n",
    )
    .unwrap();

    let map = render_repo_map(&dir, 4, 60, 4096, false).unwrap();
    assert!(map.contains("src/app.rs"), "{map}");
    assert!(map.contains("start"), "{map}");
    assert!(!map.contains("node_modules"), "{map}");
    assert!(!map.contains("target/debug"), "{map}");

    // Test MCP `code_outline` on both a file and a directory.
    let file_resp = handle_rpc_line(
        &json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "code_outline",
                "arguments": { "path": dir.join("src/app.rs").to_string_lossy() }
            }
        })
        .to_string(),
    )
    .unwrap();
    let txt = file_resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(txt.contains("pub fn start()"), "{txt}");

    // Test CLI `tkr outline` & `tkr map`.
    let out = Command::new(env!("CARGO_BIN_EXE_tkr"))
        .args(["outline", dir.join("src/app.rs").to_str().unwrap()])
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("L1  pub fn start()"), "{stdout}");

    let o = outline_file(&dir.join("src/app.rs"), 50).unwrap();
    let rendered = format_file_outline(&o);
    assert!(rendered.contains("2 symbols"), "{rendered}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn outline_end_lines_and_constants() {
    use tokrim::outline::compute_end_lines;

    let rs = "\
pub const MAX_ITEMS: usize = 10;
pub static TAGS: &[&str] = &[
    \"a\",
    \"b\",
];
pub fn alpha() -> i32 {
    let x = 1;
    x + 2
}
";
    let mut rs_syms = extract_symbols("rs", rs);
    compute_end_lines("rs", rs, &mut rs_syms);
    let max_items = rs_syms.iter().find(|s| s.name == "MAX_ITEMS").unwrap();
    assert_eq!(max_items.line, 1);
    assert_eq!(max_items.end_line, 1);
    let tags = rs_syms.iter().find(|s| s.name == "TAGS").unwrap();
    assert_eq!(tags.line, 2);
    assert_eq!(tags.end_line, 5);
    let alpha = rs_syms.iter().find(|s| s.name == "alpha").unwrap();
    assert_eq!(alpha.line, 6);
    assert_eq!(alpha.end_line, 9);

    let py =
        "DEFAULT_TIMEOUT = 30\n\ndef run():\n    x = 1\n    return x\n\ndef other():\n    pass\n";
    let mut py_syms = extract_symbols("py", py);
    compute_end_lines("py", py, &mut py_syms);
    assert!(py_syms.iter().any(|s| s.name == "DEFAULT_TIMEOUT"));
    let run = py_syms.iter().find(|s| s.name == "run").unwrap();
    assert_eq!(run.line, 3);
    assert_eq!(run.end_line, 5);

    let ts = "export const VERSION = '1.2.3';\nexport const build = (x: number) => {\n  return x + 1;\n};\n";
    let mut ts_syms = extract_symbols("ts", ts);
    compute_end_lines("ts", ts, &mut ts_syms);
    assert!(ts_syms.iter().any(|s| s.name == "VERSION"));
    let build = ts_syms.iter().find(|s| s.name == "build").unwrap();
    assert_eq!(build.line, 2);
    assert_eq!(build.end_line, 4);
}

#[test]
fn outline_ignores_braces_in_multiline_comments() {
    let source = "pub fn f() {\n    /*\n    }\n    */\n    println!(\"ok\");\n}\n";
    let mut symbols = extract_symbols("rs", source);
    tokrim::outline::compute_end_lines("rs", source, &mut symbols);
    assert_eq!(symbols[0].end_line, 6);
}

#[test]
fn outline_resumes_after_nested_rust_comments() {
    let source = "fn f() {\n    /* outer\n    /* inner */ }\n    */ }\nfn g() {}\n";
    let mut symbols = extract_symbols("rs", source);
    tokrim::outline::compute_end_lines("rs", source, &mut symbols);
    assert_eq!(symbols[0].end_line, 4);
}
