#!/bin/sh
set -eu

if ! command -v brew >/dev/null 2>&1; then
    printf '%s\n' 'Homebrew is required. Install it from https://brew.sh/' >&2
    exit 1
fi

brew install mpv yt-dlp uv rust
cargo build --release -p ytmuse-tui

bin_dir="${BIN_DIR:-${HOME}/.local/bin}"
mkdir -p "$bin_dir"
install -m 755 target/release/ytmuse "$bin_dir/ytmuse"
ln -sf "$PWD/tools/ytmuse-refresh" "$bin_dir/ytmuse-refresh"

printf 'Installed ytmuse to %s/ytmuse\n' "$bin_dir"
printf 'Run: ytmuse\n'
