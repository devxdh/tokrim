#!/usr/bin/env bash
set -euo pipefail

REPO="devxdh/tokrim"
BIN_NAME="tkr"
INSTALL_DIR="${TOKRIM_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${TOKRIM_VERSION:-latest}"

detect_target() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"

  case "$os" in
    Linux)
      case "$arch" in
        x86_64|amd64) echo "x86_64-unknown-linux-gnu" ;;
        aarch64|arm64) echo "aarch64-unknown-linux-gnu" ;;
        *) echo "Unsupported Linux architecture: $arch" >&2; exit 1 ;;
      esac
      ;;
    Darwin)
      case "$arch" in
        x86_64) echo "x86_64-apple-darwin" ;;
        arm64|aarch64) echo "aarch64-apple-darwin" ;;
        *) echo "Unsupported macOS architecture: $arch" >&2; exit 1 ;;
      esac
      ;;
    *)
      echo "Unsupported OS: $os (use install.ps1 on Windows)" >&2
      exit 1
      ;;
  esac
}

verify_sha256() {
  local file="$1"
  local sums_file="$2"
  local expected actual

  expected="$(awk -v f="$(basename "$file")" '$2 == f { print $1 }' "$sums_file")"
  if [ -z "$expected" ]; then
    echo "Checksum entry for $(basename "$file") not found in SHA256SUMS.txt" >&2
    exit 1
  fi

  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$file" | awk '{ print $1 }')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$file" | awk '{ print $1 }')"
  else
    echo "Neither sha256sum nor shasum found; cannot verify download integrity." >&2
    exit 1
  fi

  if [ "$expected" != "$actual" ]; then
    echo "SHA-256 mismatch! expected=$expected actual=$actual" >&2
    exit 1
  fi
}

main() {
  local target base_url tmp_dir archive_name
  target="$(detect_target)"
  archive_name="${BIN_NAME}-${target}.tar.gz"

  if [ "$VERSION" = "latest" ]; then
    base_url="https://github.com/${REPO}/releases/latest/download"
  else
    base_url="https://github.com/${REPO}/releases/download/${VERSION}"
  fi

  tmp_dir="$(mktemp -d)"
  trap 'rm -rf "$tmp_dir"' EXIT

  echo "Downloading ${archive_name}..."
  curl -fsSL "${base_url}/${archive_name}" -o "${tmp_dir}/${archive_name}"
  curl -fsSL "${base_url}/SHA256SUMS.txt" -o "${tmp_dir}/SHA256SUMS.txt"

  echo "Verifying SHA-256 checksum..."
  verify_sha256 "${tmp_dir}/${archive_name}" "${tmp_dir}/SHA256SUMS.txt"

  mkdir -p "$INSTALL_DIR"
  tar -xzf "${tmp_dir}/${archive_name}" -C "$tmp_dir"
  install -m 0755 "${tmp_dir}/${BIN_NAME}" "${INSTALL_DIR}/${BIN_NAME}"

  echo "Installed ${BIN_NAME} to ${INSTALL_DIR}/${BIN_NAME}"
  configure_gemini_md
  case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *) echo "Add ${INSTALL_DIR} to your PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
  esac
}

configure_gemini_md() {
  if [ "${TOKRIM_INIT_GEMINI:-0}" != "1" ]; then
    echo "Tip: re-run with TOKRIM_INIT_GEMINI=1 to add tkr rules to ~/.gemini/GEMINI.md"
    return
  fi

  local gemini_dir="${HOME}/.gemini"
  local gemini_file="${gemini_dir}/GEMINI.md"

  mkdir -p "$gemini_dir"
  if [ ! -f "$gemini_file" ]; then
    cat > "$gemini_file" <<'EOF'
## Token-Saving CLI & Web Rules
- **TKR for GitHub & HTTP:** Prefix `gh` (`pr view`, `issue view`, `run view --log*`, `api`) and `curl` commands with `tkr` (`tkr gh ...`, `tkr curl ...`). Never chain `rtk` and `tkr` together.
- **TKR Raw Recovery:** When `tkr` prints `[tkr: compacted ... | raw: /path/to/file.raw]`, inspect that `.raw` file locally with `grep` or `head` instead of re-running the command.
EOF
    echo "Created ${gemini_file} with tkr rules"
  elif ! grep -q "tkr gh" "$gemini_file" 2>/dev/null; then
    cat >> "$gemini_file" <<'EOF'
- **TKR for GitHub & HTTP:** Prefix `gh` (`pr view`, `issue view`, `run view --log*`, `api`) and `curl` commands with `tkr` (`tkr gh ...`, `tkr curl ...`). Never chain `rtk` and `tkr` together.
- **TKR Raw Recovery:** When `tkr` prints `[tkr: compacted ... | raw: /path/to/file.raw]`, inspect that `.raw` file locally with `grep` or `head` instead of re-running the command.
EOF
    echo "Appended tkr rules to ${gemini_file}"
  fi
}

main "$@"
