#!/usr/bin/env sh
set -eu

REPO="devxdh/tokrim"
BIN_NAME="tkr"
VERSION="${TOKRIM_VERSION:-latest}"

is_android_termux() {
  local os_name
  os_name="$(uname -o 2>/dev/null || true)"
  [ "$os_name" = "Android" ] && return 0
  [ "$os_name" = "GNU/Linux" ] && return 1
  [ -n "${TERMUX_VERSION:-}" ] && return 0
  [ -d /data/data/com.termux ]
}

if [ -n "${TOKRIM_INSTALL_DIR:-}" ]; then
  INSTALL_DIR="$TOKRIM_INSTALL_DIR"
elif is_android_termux && [ -n "${PREFIX:-}" ]; then
  INSTALL_DIR="${PREFIX}/bin"
else
  INSTALL_DIR="${HOME}/.local/bin"
fi

detect_target() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"

  case "$os" in
    Linux)
      case "$arch" in
        x86_64|amd64) echo "x86_64-unknown-linux-musl" ;;
        aarch64|arm64)
          if is_android_termux; then
            echo "aarch64-linux-android"
          else
            echo "aarch64-unknown-linux-musl"
          fi
          ;;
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

  expected="$(tr -d '\r' < "$sums_file" | awk -v f="$(basename "$file")" '{ name = $2; sub(/^\*/, "", name); if (name == f) print $1 }')"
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
  local target base_url archive_name
  target="$(detect_target)"
  archive_name="${BIN_NAME}-${target}.tar.gz"

  if [ "$VERSION" = "latest" ]; then
    base_url="https://github.com/${REPO}/releases/latest/download"
  else
    case "$VERSION" in
      v*) ;;
      *) VERSION="v${VERSION}" ;;
    esac
    base_url="https://github.com/${REPO}/releases/download/${VERSION}"
  fi

  # Why: not `local`, because the EXIT trap runs after `main` returns.
  tmp_dir="$(mktemp -d)"
  trap 'rm -rf "$tmp_dir"' EXIT

  echo "Downloading ${archive_name}..."
  if ! curl -fsSL "${base_url}/${archive_name}" -o "${tmp_dir}/${archive_name}"; then
    # Fallback for pinned older releases (< v1.30) that only published `-linux-gnu`.
    case "$target" in
      *-linux-musl)
        target="${target%-musl}-gnu"
        archive_name="${BIN_NAME}-${target}.tar.gz"
        echo "Falling back to ${archive_name}..."
        curl -fsSL "${base_url}/${archive_name}" -o "${tmp_dir}/${archive_name}"
        ;;
      *)
        exit 1
        ;;
    esac
  fi
  curl -fsSL "${base_url}/SHA256SUMS.txt" -o "${tmp_dir}/SHA256SUMS.txt"

  echo "Verifying SHA-256 checksum..."
  verify_sha256 "${tmp_dir}/${archive_name}" "${tmp_dir}/SHA256SUMS.txt"

  mkdir -p "$INSTALL_DIR"
  tar -xzf "${tmp_dir}/${archive_name}" -C "$tmp_dir"
  install -m 0755 "${tmp_dir}/${BIN_NAME}" "${INSTALL_DIR}/${BIN_NAME}"

  echo "Installed ${BIN_NAME} to ${INSTALL_DIR}/${BIN_NAME}"
  # Install user-level shell completions only (agent configs stay opt-in via `tkr init`).
  "${INSTALL_DIR}/${BIN_NAME}" completions --install >/dev/null 2>&1 || true
  if [ "${TOKRIM_INIT:-0}" = "1" ]; then
    "${INSTALL_DIR}/${BIN_NAME}" init --yes
  else
    echo "Next steps:"
    echo "  tkr audit        # see how much output tkr cuts on your repo"
    echo "  tkr init --hook  # connect tkr to your AI agents"
  fi
  case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *) echo "Add ${INSTALL_DIR} to your PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
  esac
}

main "$@"
