#!/usr/bin/env bash
# Installs the pinned trunk / wasm-pack release binaries. The single source of
# their versions: ci.yml, deploy.yml and .claude/hooks/session-start.sh call this.
#
#   scripts/install-wasm-tools.sh [trunk] [wasm-pack]   (no args: both)
#
# Idempotent: a tool whose `--version` already reports the pinned version is
# skipped. Installs into $INSTALL_DIR (default: ${CARGO_HOME:-$HOME/.cargo}/bin).
# Release tarballs only — cargo-binstall's source fallback for trunk fails to
# compile lightningcss.
set -euo pipefail

TRUNK_VERSION=0.22.2
WASM_PACK_VERSION=0.15.1

INSTALL_DIR="${INSTALL_DIR:-${CARGO_HOME:-$HOME/.cargo}/bin}"
mkdir -p "$INSTALL_DIR"

# has_version <cmd> <version>: <cmd> is on PATH or in INSTALL_DIR and reports <version>.
has_version() {
    local bin
    bin="$(command -v "$1" 2>/dev/null || echo "$INSTALL_DIR/$1")"
    [ -x "$bin" ] && "$bin" --version 2>/dev/null | grep -qw "$2"
}

install_trunk() {
    has_version trunk "$TRUNK_VERSION" && return 0
    curl -sSfL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz" \
        | tar -xz -C "$INSTALL_DIR" trunk
}

install_wasm_pack() {
    has_version wasm-pack "$WASM_PACK_VERSION" && return 0
    local dir="wasm-pack-v${WASM_PACK_VERSION}-x86_64-unknown-linux-musl"
    curl -sSfL "https://github.com/rustwasm/wasm-pack/releases/download/v${WASM_PACK_VERSION}/${dir}.tar.gz" \
        | tar -xz --strip-components=1 -C "$INSTALL_DIR" "$dir/wasm-pack"
}

[ "$#" -gt 0 ] || set -- trunk wasm-pack
for tool in "$@"; do
    case "$tool" in
        trunk) install_trunk ;;
        wasm-pack) install_wasm_pack ;;
        *) echo "install-wasm-tools: unknown tool '$tool' (expected trunk or wasm-pack)" >&2; exit 2 ;;
    esac
    "$INSTALL_DIR/$tool" --version 2>/dev/null || "$tool" --version
done
