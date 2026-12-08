#!/bin/sh
set -eu

if ! command -v brew >/dev/null 2>&1; then
    printf '%s\n' 'Homebrew is required. Install it from https://brew.sh/' >&2
    exit 1
fi

ensure_tool() {
    tool="$1"
    formula="$2"
    if command -v "$tool" >/dev/null 2>&1; then
        printf '%s already installed\n' "$tool"
    else
        brew install "$formula"
    fi
}

# Avoid upgrading existing formulae. Intel macOS may build large dependencies
# from source when Homebrew has no compatible bottle.
ensure_tool mpv mpv
ensure_tool yt-dlp yt-dlp
ensure_tool uv uv
if ! command -v cargo >/dev/null 2>&1; then
    if ! command -v curl >/dev/null 2>&1; then
        printf '%s\n' 'curl is required to install Rust from rustup.rs.' >&2
        exit 1
    fi
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path
fi
if [ -f "${HOME}/.cargo/env" ]; then
    # shellcheck disable=SC1091
    . "${HOME}/.cargo/env"
fi

if ! command -v cargo >/dev/null 2>&1; then
    printf '%s\n' 'Rust cargo was not found after rustup-init.' >&2
    exit 1
fi

cargo build --release -p ytmuse-tui

bin_dir="${BIN_DIR:-${HOME}/.local/bin}"
mkdir -p "$bin_dir"
install -m 755 target/release/ytmuse "$bin_dir/ytmuse"
ln -sf "$PWD/tools/ytmuse-refresh" "$bin_dir/ytmuse-refresh"

printf 'Installed ytmuse to %s/ytmuse\n' "$bin_dir"
printf 'Run: ytmuse\n'
