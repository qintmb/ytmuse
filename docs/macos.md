# macOS playback

ytmuse runs its TUI natively in Terminal. Audio playback uses external `mpv`
and `yt-dlp` processes.

Install from source with Homebrew:

```sh
./scripts/install-macos.sh
```

The installer installs only missing tools with Homebrew, installs the Rust
toolchain with rustup when needed, builds the `ytmuse` binary, and installs it
to `~/.local/bin`. It avoids upgrading existing formulae and avoids Homebrew's
large `rust` and `rustup` formula source builds.

For manual setup:

```sh
brew install mpv yt-dlp uv
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path
cargo build --release -p ytmuse-tui
```

Refresh YouTube Music cookies from Brave:

```sh
tools/ytmuse-refresh
```

The helper writes `~/Library/Application Support/ytmuse/cookie.txt` with mode
`0600`, restarts an already-running service so the new cookies take effect,
then starts ytmuse. Cookie values never enter logs.

The cookie file authenticates InnerTube requests. The first mpv adapter uses
direct public YouTube Music URLs; private or region-restricted playback may
still require a future yt-dlp cookie-file adapter.

Known limitations:

- `mpv` and `yt-dlp` must remain installed on `PATH`.
- Queue advancement is controlled by ytmuse; mpv currently loads one track at a time.
- macOS spectrum and WebView login UI are unavailable.
