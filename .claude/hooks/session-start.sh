#!/usr/bin/env bash
# Provisions a Claude Code on the web container with every tool referenced in
# CLAUDE.md. Idempotent: anything already present is skipped.
#
#   sync  : Rust toolchain (wasm32 + rustfmt + clippy), cargo-binstall, trunk,
#           wasm-pack, cargo-edit, ast-grep, fd, ripgrep, Chrome + matching
#           chromedriver for `wasm-pack test --headless --chrome`
#   async : sem + weave (no prebuilt binaries, ~10 min source build) — logged
#           to $LOG_DIR/sem-weave.log; git diff/merge drivers are wired up when done
#
# A tool that fails to install is logged and skipped, so one network hiccup
# does not leave the session without everything else.
set -euo pipefail

[ "${CLAUDE_CODE_REMOTE:-}" = "true" ] || exit 0

REPO="${CLAUDE_PROJECT_DIR:-$(cd "$(dirname "$0")/../.." && pwd)}"
TOOLS_BIN=/opt/claude-tools/bin   # prepended to PATH, shadows /opt/node22/bin/chromedriver
LOG_DIR=/tmp/claude-session-start
mkdir -p "$TOOLS_BIN" "$LOG_DIR"
export PATH="$TOOLS_BIN:$HOME/.cargo/bin:$PATH"

have() { command -v "$1" >/dev/null 2>&1; }
log() { echo "session-start: $*" >&2; }
# try <what> <cmd...>: run cmd; on failure log it and carry on.
try() { local what="$1"; shift; "$@" || log "could not install $what; continuing without it"; }

apt_install() {
    have apt-get || return 1
    if [ -z "${APT_UPDATED:-}" ]; then
        apt-get update -qq >/dev/null 2>&1 || true
        APT_UPDATED=1
    fi
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "$@" >/dev/null 2>&1
}

# Persist PATH for the session's Bash commands.
if [ -n "${CLAUDE_ENV_FILE:-}" ]; then
    echo "export PATH=\"$TOOLS_BIN:\$HOME/.cargo/bin:\$PATH\"" >> "$CLAUDE_ENV_FILE"
fi

# --- Rust toolchain (channel, target and components come from rust-toolchain.toml;
# rustup installs whatever is missing on first use inside the repo) -------------
try "the Rust toolchain" sh -c 'cd "$1" && rustup show active-toolchain >/dev/null 2>&1 || rustup toolchain install' _ "$REPO"

# --- cargo-binstall (installer script and binary pinned to one release) --------
BINSTALL_VERSION=1.29.0
install_binstall() {
    curl -sSfL "https://raw.githubusercontent.com/cargo-bins/cargo-binstall/v$BINSTALL_VERSION/install-from-binstall-release.sh" \
        | BINSTALL_VERSION="$BINSTALL_VERSION" bash >/dev/null 2>&1
}
have cargo-binstall || try cargo-binstall install_binstall

# --- trunk + wasm-pack (pinned versions live in scripts/install-wasm-tools.sh,
# shared with ci.yml and deploy.yml) --------------------------------------------
try "trunk/wasm-pack" "$REPO/scripts/install-wasm-tools.sh" >/dev/null

# --- cargo-edit (cargo upgrade) ------------------------------------------------
have cargo-upgrade || try cargo-edit cargo binstall -y --quiet cargo-edit

# --- ast-grep (/usr/bin/sg on Debian/Ubuntu is shadow-utils, not ast-grep) -------
if ! have ast-grep; then
    npm install -g --silent @ast-grep/cli >/dev/null 2>&1 || try ast-grep cargo binstall -y --quiet ast-grep
fi

# --- fd (Debian packages it as `fdfind`) ---------------------------------------
if ! have fd; then
    if ! have fdfind; then
        apt_install fd-find || try fd cargo binstall -y --quiet fd-find
    fi
    have fdfind && ! have fd && ln -sf "$(command -v fdfind)" "$TOOLS_BIN/fd"
fi

# --- ripgrep -------------------------------------------------------------------
have rg || apt_install ripgrep || try ripgrep cargo binstall -y --quiet ripgrep

# --- Chrome + chromedriver matching its major version ----------------------------
# Playwright's Chromium is preinstalled; the chromedriver npm ships in /opt/node22/bin
# usually targets a newer Chrome, so fetch the exact Chrome-for-Testing driver.
# Newer Playwright builds unpack to chrome-linux64/, older ones to chrome-linux/.
CHROME="$(ls -d "${PLAYWRIGHT_BROWSERS_PATH:-/opt/pw-browsers}"/chromium-*/chrome-linux{,64}/chrome 2>/dev/null | sort -V | tail -1 || true)"
if [ -z "$CHROME" ]; then
    log "no Playwright Chromium found; WASM tests may fail"
else
    ln -sf "$CHROME" "$TOOLS_BIN/google-chrome"
    CHROME_VER="$("$CHROME" --version | grep -oE '[0-9]+(\.[0-9]+){3}' || true)"
    DRIVER_VER="$("$TOOLS_BIN/chromedriver" --version 2>/dev/null | grep -oE '[0-9]+(\.[0-9]+){3}' || true)"
    if [ "$CHROME_VER" != "$DRIVER_VER" ]; then
        tmp="$(mktemp -d)"
        if curl -sSfLo "$tmp/cd.zip" \
            "https://storage.googleapis.com/chrome-for-testing-public/$CHROME_VER/linux64/chromedriver-linux64.zip"; then
            python3 -c "import zipfile,sys; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])" "$tmp/cd.zip" "$tmp"
            install -m755 "$tmp/chromedriver-linux64/chromedriver" "$TOOLS_BIN/chromedriver"
        else
            log "no chromedriver $CHROME_VER on Chrome for Testing; WASM tests may fail"
        fi
        rm -rf "$tmp"
    fi
fi

# --- sem + weave (source build, in the background) --------------------------------
configure_sem_weave() {
    git -C "$REPO" config merge.weave.name "Entity-level semantic merge"
    git -C "$REPO" config merge.weave.driver "$(command -v weave-driver) %O %A %B %L %P"
    sem telemetry off >/dev/null 2>&1 || true
    sem setup >/dev/null 2>&1 || true
}
if have sem && have weave && have weave-driver; then
    configure_sem_weave
else
    (
        cargo binstall -y --quiet sem-cli weave-cli weave-driver && configure_sem_weave
    ) > "$LOG_DIR/sem-weave.log" 2>&1 &
    disown
    log "building sem + weave in the background (log: $LOG_DIR/sem-weave.log)"
fi

exit 0
