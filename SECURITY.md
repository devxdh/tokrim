# Security Policy

## Supported Versions

Only the latest `1.x` release of `tokrim` (`tkr`) receives security updates.

| Version | Supported |
| :--- | :--- |
| `1.x` (latest) | Yes |
| `< 1.0.0` | No |

---

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

Report vulnerabilities privately using [GitHub Security Advisories](https://github.com/devxdh/tokrim/security/advisories/new).

Include:
- `tkr --version` and OS/architecture
- Steps or sample input to reproduce the issue (for example, a panicking HTML/Markdown/JSON payload, path traversal, or permission bug)
- Potential impact

As a solo-maintained open-source project, I aim to acknowledge reports within 72 hours and ship a fix as quickly as possible.

---

## Security Design & Threat Boundaries

- **Local-only processing:** `tkr` sends no telemetry and never calls an LLM API. In wrapper mode it only executes allowlisted upstream binaries found in `$PATH` (explicitly skipping `tkr` itself to prevent self-invocation loops). The only optional network check is the cached release check (`tkr __check-update`), which can be disabled with `TOKRIM_NO_UPDATE_CHECK=1`.
- **Spill-to-file permissions:** Temporary `.raw` recovery files are written to `$XDG_RUNTIME_DIR/tokrim` (or `/tmp/tokrim-<uid>`) with `0700` directory and `0600` file permissions on Unix, and expire after 24 hours. Because upstream CLI outputs can contain private repo data, treat `.raw` files as sensitive.
- **Memory & parser safety:** `tkr` caps in-memory `stdout` buffering at `32 MB` (`MAX_CAPTURE_BYTES`) before streaming directly, and uses safe Rust for all HTML/Markdown/JSON/log parsing (`unsafe` is restricted to `libc::fstat`, `libc::access`, and `libc::getuid` under `#[cfg(unix)]`).
- **Verified installers:** [install.sh](install.sh) and [install.ps1](install.ps1) verify `SHA256SUMS.txt` before extracting release archives and do not modify agent configs unless `tkr init` or `TOKRIM_INIT=1` is explicitly requested.
