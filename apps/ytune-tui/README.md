# ytmuse TUI

Terminal YouTube Music client. A background service owns playback, so music
continues after closing the interface.

## Commands

```sh
ytmuse                         # open the TUI
ytmuse on                      # start service
ytmuse off                     # stop service
ytmuse play "daft punk"        # search and play
ytmuse pause
ytmuse next
ytmuse vol 40
ytmuse seek 1:30
ytmuse status --json
```

Other commands: `toggle`, `stop`, `prev`, `like`, `dislike`, `queue`, and
`login`.

## Architecture

- ratatui terminal UI
- background service over a local Unix socket or Windows named pipe
- InnerTube API for search, library, lyrics, and queue data
- macOS player: mpv JSON IPC with yt-dlp
- Linux player: WebKitGTK
- Windows player: WebView2

## macOS

From the repository root:

```sh
./scripts/install-macos.sh
```

The installer uses Homebrew for `mpv`, `yt-dlp`, and `uv`. If Cargo is
missing, it installs Rust through the official prebuilt rustup installer, not
Homebrew's Rust formula. See [docs/macos.md](../../docs/macos.md).

## Linux

Install WebKitGTK, GTK3, and GStreamer runtime packages before building.
Playback requires an active graphical session.

```sh
cargo build --release -p ytmuse-tui
```

## Development

```sh
cargo test -p ytmuse-tui
cargo run -p ytmuse-tui
```

## Updating

Open Settings and select `Verificar`. A compatible release changes the button
to `Atualizar <version>`. Selecting it downloads the platform binary, checks
its SHA-256 digest, replaces ytmuse, and restarts the TUI. Missing platform
assets fall back to the [GitHub Releases](https://github.com/qintmb/ytmuse/releases)
page for manual installation.
