//! Project detection and read-only audit command planning for `tkr audit`.

use std::collections::BTreeSet;
use std::path::Path;

use super::{
    AuditOptions, DEFAULT_CHECK_TIMEOUT_SECS, DEFAULT_ONLINE_TIMEOUT_SECS,
    DEFAULT_READONLY_TIMEOUT_SECS, DEFAULT_TEST_TIMEOUT_SECS, PlannedCmd, SkippedEntry,
};
use crate::router::TargetTool;
use crate::runner;

/// Signals discovered from project files without running any repo code.
#[derive(Debug, Default, Clone)]
pub struct RepoSignals {
    pub git: bool,
    pub is_github: bool,
    pub is_gitlab: bool,
    pub gh_actions: bool,
    pub rust: bool,
    pub python: bool,
    pub python_ruff: bool,
    pub python_mypy: bool,
    pub python_pytest: bool,
    pub js_ts: bool,
    pub typescript: bool,
    pub bun: bool,
    pub has_npm_test: bool,
    pub eslint: bool,
    pub oxlint: bool,
    pub biome: bool,
    pub prettier: bool,
    pub vitest: bool,
    pub jest: bool,
    pub go: bool,
    pub golangci_lint: bool,
    pub docker: bool,
    pub k8s: bool,
    pub terraform: bool,
    pub cpp: bool,
    pub make: bool,
    pub jvm: bool,
}

impl RepoSignals {
    /// Inspects standard project files and directories in `dir`.
    pub fn detect(dir: &Path) -> Self {
        let git_entry = dir.join(".git");
        let mut s = Self {
            git: git_entry.exists(),
            ..Default::default()
        };
        if s.git {
            // Support both regular `.git/` directories and `.git` worktree/submodule files.
            let cfg_path = if git_entry.is_dir() {
                Some(git_entry.join("config"))
            } else {
                std::fs::read_to_string(&git_entry)
                    .ok()
                    .and_then(|c| {
                        c.lines()
                            .find_map(|l| l.trim().strip_prefix("gitdir:").map(str::trim))
                            .map(|gd| {
                                let p = Path::new(gd);
                                if p.is_absolute() {
                                    p.to_path_buf()
                                } else {
                                    dir.join(p)
                                }
                            })
                    })
                    .map(|gd| gd.join("config"))
            };
            if let Some(cfg_p) = cfg_path
                && let Ok(cfg) = std::fs::read_to_string(cfg_p)
            {
                let lower = cfg.to_ascii_lowercase();
                s.is_github = lower.contains("github.com");
                s.is_gitlab = lower.contains("gitlab.com");
            }
        }
        s.gh_actions = dir.join(".github").join("workflows").is_dir();
        s.rust = dir.join("Cargo.toml").exists();

        let pyproject_text = std::fs::read_to_string(dir.join("pyproject.toml")).ok();
        s.python = pyproject_text.is_some()
            || dir.join("pytest.ini").exists()
            || dir.join("setup.py").exists()
            || dir.join("requirements.txt").exists();
        if s.python {
            let py_lower = pyproject_text
                .as_deref()
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            s.python_ruff = py_lower.contains("[tool.ruff]")
                || dir.join("ruff.toml").exists()
                || dir.join(".ruff.toml").exists();
            s.python_mypy = py_lower.contains("[tool.mypy]")
                || dir.join("mypy.ini").exists()
                || dir.join(".mypy.ini").exists();
            s.python_pytest = py_lower.contains("[tool.pytest")
                || dir.join("pytest.ini").exists()
                || dir.join("conftest.py").exists()
                || dir.join("tests").is_dir();
        }

        s.typescript = dir.join("tsconfig.json").exists();
        s.bun = dir.join("bun.lock").exists() || dir.join("bun.lockb").exists();
        if let Ok(pkg_text) = std::fs::read_to_string(dir.join("package.json")) {
            s.js_ts = true;
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&pkg_text) {
                if let Some(test_cmd) = val
                    .get("scripts")
                    .and_then(|sc| sc.get("test"))
                    .and_then(|v| v.as_str())
                {
                    s.has_npm_test =
                        !test_cmd.trim().is_empty() && !test_cmd.contains("no test specified");
                }
                let has_dep = |name: &str| {
                    val.get("dependencies").and_then(|d| d.get(name)).is_some()
                        || val
                            .get("devDependencies")
                            .and_then(|d| d.get(name))
                            .is_some()
                };
                s.eslint = has_dep("eslint");
                s.oxlint = has_dep("oxlint");
                s.biome = has_dep("@biomejs/biome");
                s.prettier = has_dep("prettier");
                s.vitest = has_dep("vitest");
                s.jest = has_dep("jest");
            }
        }
        s.eslint = s.eslint
            || dir.join("eslint.config.js").exists()
            || dir.join("eslint.config.mjs").exists()
            || dir.join("eslint.config.ts").exists()
            || dir.join(".eslintrc.json").exists()
            || dir.join(".eslintrc.js").exists();
        s.oxlint = s.oxlint || dir.join(".oxlintrc.json").exists();
        s.biome = s.biome || dir.join("biome.json").exists() || dir.join("biome.jsonc").exists();
        s.prettier = s.prettier
            || dir.join(".prettierrc").exists()
            || dir.join(".prettierrc.json").exists()
            || dir.join("prettier.config.js").exists();
        s.vitest = s.vitest
            || dir.join("vitest.config.ts").exists()
            || dir.join("vitest.config.js").exists();
        s.jest =
            s.jest || dir.join("jest.config.js").exists() || dir.join("jest.config.ts").exists();

        s.go = dir.join("go.mod").exists();
        s.golangci_lint = dir.join(".golangci.yml").exists() || dir.join(".golangci.yaml").exists();

        s.docker = dir.join("Dockerfile").exists()
            || dir.join("Containerfile").exists()
            || dir.join("docker-compose.yml").exists()
            || dir.join("docker-compose.yaml").exists()
            || dir.join("compose.yml").exists()
            || dir.join("compose.yaml").exists();

        s.k8s = dir.join("Chart.yaml").exists()
            || dir.join("kustomization.yaml").exists()
            || dir.join("kustomization.yml").exists()
            || dir.join("k8s").is_dir()
            || dir.join("kubernetes").is_dir()
            || dir.join("helm").is_dir()
            || dir.join("charts").is_dir();

        s.terraform = dir.join(".terraform").is_dir()
            || std::fs::read_dir(dir).ok().is_some_and(|entries| {
                entries.flatten().any(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|ext| ext == "tf" || ext == "tofu")
                })
            });

        s.cpp = dir.join("CMakeLists.txt").exists();
        s.make = dir.join("Makefile").exists() || dir.join("GNUmakefile").exists();
        s.jvm = dir.join("pom.xml").exists()
            || dir.join("build.gradle").exists()
            || dir.join("build.gradle.kts").exists();
        s
    }

    /// Returns short project-kind labels for the header and JSON output.
    pub fn kind_labels(&self) -> Vec<String> {
        let mut kinds = Vec::new();
        if self.git {
            kinds.push("git".to_string());
        }
        if self.rust {
            kinds.push("rust".to_string());
        }
        if self.python {
            kinds.push("python".to_string());
        }
        if self.js_ts {
            kinds.push("js/ts".to_string());
        }
        if self.typescript {
            kinds.push("typescript".to_string());
        }
        if self.go {
            kinds.push("go".to_string());
        }
        if self.docker {
            kinds.push("docker".to_string());
        }
        if self.k8s {
            kinds.push("k8s".to_string());
        }
        if self.terraform {
            kinds.push("terraform".to_string());
        }
        if self.cpp {
            kinds.push("c/c++".to_string());
        }
        if self.jvm {
            kinds.push("jvm".to_string());
        }
        kinds
    }
}

/// Detects project types present in `dir`.
pub fn detect_project_kinds(dir: &Path) -> Vec<String> {
    RepoSignals::detect(dir).kind_labels()
}

pub(super) fn s(items: &[&str]) -> Vec<String> {
    items.iter().map(|v| (*v).to_string()).collect()
}

pub(super) fn build_plan(
    dir: &Path,
    sig: &RepoSignals,
    opts: &AuditOptions,
) -> (Vec<PlannedCmd>, Vec<SkippedEntry>) {
    let mut cmds = Vec::new();
    let mut skipped = Vec::new();

    if sig.git {
        cmds.push(PlannedCmd {
            label: "git status".to_string(),
            tool: TargetTool::Git,
            args: s(&["status"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
        cmds.push(PlannedCmd {
            label: "git log -n 40".to_string(),
            tool: TargetTool::Git,
            args: s(&["log", "-n", "40"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
        cmds.push(PlannedCmd {
            label: "git diff".to_string(),
            tool: TargetTool::Git,
            args: s(&["diff"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
        cmds.push(PlannedCmd {
            label: "git show HEAD".to_string(),
            tool: TargetTool::Git,
            args: s(&["show", "HEAD"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
    } else {
        skipped.push(SkippedEntry {
            label: "git".to_string(),
            reason: "not a git repo".to_string(),
        });
    }

    cmds.push(PlannedCmd {
        label: "ls -la".to_string(),
        tool: TargetTool::Ls,
        args: s(&["-la"]),
        env: vec![],
        include_stderr: false,
        default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
        may_write_cache: false,
    });
    // On Windows, `C:\Windows\System32\find.exe` is a text search utility, not GNU find.
    let find_is_system32 = cfg!(windows)
        && runner::find_upstream_binary("find").is_some_and(|p| {
            p.to_string_lossy()
                .to_ascii_lowercase()
                .contains("system32")
        });
    if !find_is_system32 {
        cmds.push(PlannedCmd {
            label: "find . -maxdepth 4".to_string(),
            tool: TargetTool::Find,
            args: s(&[".", "-maxdepth", "4"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }

    if runner::find_upstream_binary("rg").is_some() {
        cmds.push(PlannedCmd {
            label: "rg -n (functions/classes)".to_string(),
            tool: TargetTool::Rg,
            args: s(&["-n", r"\b(fn|def|func|class)\b"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
    } else {
        cmds.push(PlannedCmd {
            label: "grep -rn (functions/classes)".to_string(),
            tool: TargetTool::Grep,
            args: s(&["-rnE", r"\b(fn|def|func|class)\b", "."]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_READONLY_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }

    // Static checks / linters (--checks)
    let mut check_candidates = Vec::new();
    if sig.rust {
        let check_args = if dir.join("Cargo.lock").exists() {
            s(&["check", "--locked"])
        } else {
            s(&["check"])
        };
        check_candidates.push(PlannedCmd {
            label: "cargo check".to_string(),
            tool: TargetTool::Cargo,
            args: check_args,
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
            may_write_cache: true,
        });
    }
    if sig.python {
        if sig.python_ruff && runner::find_upstream_binary("ruff").is_some() {
            check_candidates.push(PlannedCmd {
                label: "ruff check --no-cache .".to_string(),
                tool: TargetTool::Ruff,
                args: s(&["check", "--no-cache", "."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
        if sig.python_mypy && runner::find_upstream_binary("mypy").is_some() {
            check_candidates.push(PlannedCmd {
                label: "mypy --no-incremental .".to_string(),
                tool: TargetTool::Mypy,
                args: s(&["--no-incremental", "."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
    }
    if sig.go {
        check_candidates.push(PlannedCmd {
            label: "go vet ./...".to_string(),
            tool: TargetTool::Go,
            args: s(&["vet", "./..."]),
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.typescript && runner::find_upstream_binary("tsc").is_some() {
        check_candidates.push(PlannedCmd {
            label: "tsc --noEmit".to_string(),
            tool: TargetTool::Tsc,
            args: s(&["--noEmit"]),
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.js_ts {
        if sig.oxlint && runner::find_upstream_binary("oxlint").is_some() {
            check_candidates.push(PlannedCmd {
                label: "oxlint .".to_string(),
                tool: TargetTool::Oxlint,
                args: s(&["."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
        if sig.eslint && runner::find_upstream_binary("eslint").is_some() {
            check_candidates.push(PlannedCmd {
                label: "eslint .".to_string(),
                tool: TargetTool::Eslint,
                args: s(&["."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
        if sig.biome && runner::find_upstream_binary("biome").is_some() {
            check_candidates.push(PlannedCmd {
                label: "biome check .".to_string(),
                tool: TargetTool::Biome,
                args: s(&["check", "."]),
                env: vec![],
                include_stderr: true,
                default_timeout_secs: DEFAULT_CHECK_TIMEOUT_SECS,
                may_write_cache: false,
            });
        }
    }

    if opts.checks {
        cmds.extend(check_candidates);
    } else {
        for cand in check_candidates {
            skipped.push(SkippedEntry {
                label: cand.label,
                reason: "skipped by default (pass --checks)".to_string(),
            });
        }
    }

    // Test suites (--with-tests)
    let mut test_candidates = Vec::new();
    if sig.rust {
        let test_args = if dir.join("Cargo.lock").exists() {
            s(&["test", "--locked"])
        } else {
            s(&["test"])
        };
        test_candidates.push(PlannedCmd {
            label: "cargo test".to_string(),
            tool: TargetTool::Cargo,
            args: test_args,
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_TEST_TIMEOUT_SECS,
            may_write_cache: true,
        });
    }
    if sig.python && sig.python_pytest {
        test_candidates.push(PlannedCmd {
            label: "pytest".to_string(),
            tool: TargetTool::Pytest,
            args: s(&["-p", "no:cacheprovider"]),
            env: vec![("PYTHONDONTWRITEBYTECODE", "1")],
            include_stderr: true,
            default_timeout_secs: DEFAULT_TEST_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.go {
        test_candidates.push(PlannedCmd {
            label: "go test ./...".to_string(),
            tool: TargetTool::Go,
            args: s(&["test", "./..."]),
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_TEST_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.js_ts && sig.has_npm_test {
        test_candidates.push(PlannedCmd {
            label: "npm test".to_string(),
            tool: TargetTool::Npm,
            args: s(&["test"]),
            env: vec![],
            include_stderr: true,
            default_timeout_secs: DEFAULT_TEST_TIMEOUT_SECS,
            may_write_cache: true,
        });
    }

    if opts.with_tests {
        cmds.extend(test_candidates);
    } else {
        for cand in test_candidates {
            skipped.push(SkippedEntry {
                label: cand.label,
                reason: "skipped by default (pass --with-tests)".to_string(),
            });
        }
    }

    // Online / daemon read-only tools (--online) — only when the repo actually uses them
    let mut online_candidates = Vec::new();
    if (sig.is_github || sig.gh_actions) && runner::find_upstream_binary("gh").is_some() {
        online_candidates.push(PlannedCmd {
            label: "gh pr list".to_string(),
            tool: TargetTool::Gh,
            args: s(&["pr", "list", "--limit", "20"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
        online_candidates.push(PlannedCmd {
            label: "gh run list".to_string(),
            tool: TargetTool::Gh,
            args: s(&["run", "list", "--limit", "20"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.docker && runner::find_upstream_binary("docker").is_some() {
        online_candidates.push(PlannedCmd {
            label: "docker ps".to_string(),
            tool: TargetTool::Docker,
            args: s(&["ps"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
        online_candidates.push(PlannedCmd {
            label: "docker images".to_string(),
            tool: TargetTool::Docker,
            args: s(&["images"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }
    if sig.k8s && runner::find_upstream_binary("kubectl").is_some() {
        online_candidates.push(PlannedCmd {
            label: "kubectl get pods".to_string(),
            tool: TargetTool::Kubectl,
            args: s(&["get", "pods"]),
            env: vec![],
            include_stderr: false,
            default_timeout_secs: DEFAULT_ONLINE_TIMEOUT_SECS,
            may_write_cache: false,
        });
    }

    if opts.online {
        cmds.extend(online_candidates);
    } else {
        for cand in online_candidates {
            skipped.push(SkippedEntry {
                label: cand.label,
                reason: "skipped by default (pass --online)".to_string(),
            });
        }
    }

    (cmds, skipped)
}

pub(super) fn find_also_available(
    sig: &RepoSignals,
    ran_or_skipped: &BTreeSet<String>,
) -> Vec<String> {
    let mut relevant: Vec<&str> = Vec::new();
    if sig.is_gitlab {
        relevant.push("glab");
    }
    if sig.terraform {
        relevant.push("terraform");
        relevant.push("tofu");
    }
    if sig.golangci_lint {
        relevant.push("golangci-lint");
    }
    if sig.vitest {
        relevant.push("vitest");
    }
    if sig.jest {
        relevant.push("jest");
    }
    if sig.bun {
        relevant.push("bun");
    }
    if sig.prettier {
        relevant.push("prettier");
    }
    if sig.jvm {
        relevant.push("mvn");
        relevant.push("gradle");
    }
    if sig.cpp {
        relevant.push("ctest");
        relevant.push("ninja");
    }
    if sig.make {
        relevant.push("make");
    }

    relevant
        .into_iter()
        .filter(|name| {
            !ran_or_skipped.contains(*name) && runner::find_upstream_binary(name).is_some()
        })
        .map(str::to_string)
        .collect()
}
