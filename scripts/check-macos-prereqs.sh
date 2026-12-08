#!/bin/sh
set -eu

missing=0
for tool in mpv yt-dlp; do
    if command -v "$tool" >/dev/null 2>&1; then
        printf '%s: %s\n' "$tool" "$(command -v "$tool")"
    else
        printf '%s: missing (brew install %s)\n' "$tool" "$tool" >&2
        missing=1
    fi
done

exit "$missing"
