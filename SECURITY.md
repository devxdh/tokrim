# Security Policy

## Supported Versions

Only the latest `0.1.x` release of `tokrim` (`tkr`) receives security updates.

| Version | Supported |
| :--- | :--- |
| `0.1.x` (latest) | Yes |
| `< 0.1.0` | No |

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

- **Local-only processing:** `tkr` makes no outbound network requests and sends no telemetry. It only executes the upstream `gh`, `curl`, or `wget` binary found in `$PATH` (explicitly skipping `tkr` itself to prevent self-invocation loops).
- **Spill-to-file permissions:** Temporary `.raw` recovery files are written to `$XDG_RUNTIME_DIR/tokrim` (or `/tmp/tokrim-<uid>`) with `0700` directory and `0600` file permissions on Unix, and expire after 24 hours. Because upstream `gh`/`curl` responses can contain private repo data, treat `.raw` files as sensitive.
- **Memory & parser safety:** `tkr` caps in-memory `stdout` buffering at `32 MB` (`MAX_CAPTURE_BYTES`) before streaming directly, and uses safe Rust for all HTML/Markdown/JSON/log parsing (`unsafe` is restricted to `libc::fstat` and `libc::getuid` under `#[cfg(unix)]`).
- **Verified installers:** [install.sh](install.sh) and [install.ps1](install.ps1) verify `SHA256SUMS.txt` before extracting release archives and do not modify agent configs unless `tkr init` or `TOKRIM_INIT=1` is explicitly requested.
