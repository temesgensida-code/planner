#!/usr/bin/env bash
set -euo pipefail

REPO_URL="https://github.com/temesgensida-code/planner"
TARBALL_URL="${REPO_URL}/archive/refs/heads/main.tar.gz"
INSTALL_DIR="${PLANNER_INSTALL_DIR:-$HOME/.local/bin}"
BIN_NAME="planner"

info() {
    printf '==> %s\n' "$1"
}

err() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

if ! command -v cargo >/dev/null 2>&1; then
    err "Rust/Cargo is required to build planner.
Install Rust via rustup first:
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
fi

TMP_DIR="$(mktemp -d)"
cleanup() {
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT

SRC_DIR="$TMP_DIR/planner"

if command -v git >/dev/null 2>&1; then
    info "Cloning planner from GitHub..."
    git clone --depth 1 --branch main "${REPO_URL}.git" "$SRC_DIR" >/dev/null 2>&1 || \
        err "Failed to clone ${REPO_URL}.git"
elif command -v curl >/dev/null 2>&1 && command -v tar >/dev/null 2>&1; then
    info "Downloading planner source archive from GitHub..."
    mkdir -p "$SRC_DIR"
    curl -fsSL "$TARBALL_URL" | tar -xz --strip-components=1 -C "$SRC_DIR"
else
    err "Either git, or curl + tar is required to download planner."
fi

info "Building release binary (this may take a moment)..."
cargo build --release --manifest-path "$SRC_DIR/Cargo.toml"

mkdir -p "$INSTALL_DIR"
install -m 755 "$SRC_DIR/target/release/$BIN_NAME" "$INSTALL_DIR/$BIN_NAME"

info "Installed $BIN_NAME to $INSTALL_DIR/$BIN_NAME"

case ":${PATH}:" in
    *":${INSTALL_DIR}:"*)
        info "Run '$BIN_NAME' from anywhere in your terminal."
        ;;
    *)
        printf '\nNote: %s is not in your PATH.\n' "$INSTALL_DIR"
        printf 'Add this to your shell profile (~/.bashrc, ~/.zshrc, etc.):\n'
        printf '  export PATH="%s:$PATH"\n' "$INSTALL_DIR"
        ;;
esac
