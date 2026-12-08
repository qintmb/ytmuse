# ytmuse

YouTube Music TUI for macOS, Linux and Windows.

ytmuse combines a ratatui terminal interface, background playback service,
YouTube Music InnerTube API, and platform-specific audio players.

[Releases](https://github.com/qintmb/ytmuse/releases) · [Source](https://github.com/qintmb/ytmuse)

## How it works

```text
ytmuse TUI
    │ Unix socket / named pipe
background service
    ├─ InnerTube API: search, library, lyrics, queue
    └─ player
         ├─ macOS: mpv + yt-dlp
         ├─ Linux: WebKitGTK
         └─ Windows: WebView2
```

The service owns playback. Closing the TUI does not stop music.

## macOS installation

Homebrew support is available through the included installer. It installs
Homebrew dependencies, builds ytmuse, and places the binary in `~/.local/bin`.

```sh
git clone https://github.com/qintmb/ytmuse.git
cd ytmuse
./scripts/install-macos.sh
ytmuse
```

The installer installs only missing tools:

```sh
brew install mpv yt-dlp uv
```

It does not upgrade existing Homebrew formulae. This matters on Intel Macs,
where Homebrew may build missing or outdated formulae from source.

If Rust is missing, the installer uses the official prebuilt rustup installer.
It does not install the Homebrew `rust` or `rustup` formulae.

Homebrew does not currently provide an official `ytmuse` formula. The script
uses Homebrew for dependencies, then builds ytmuse from source.

Refresh Brave cookies for signed-in API requests:

```sh
tools/ytmuse-refresh
```

The helper writes `~/Library/Application Support/ytmuse/cookie.txt` with mode
`0600`. It supports Homebrew `uv` and `~/.local/bin/uv`.
If the background service is already running, it restarts the service so the
new cookies take effect.

More details: [macOS guide](docs/macos.md).

## Linux installation

Linux is supported on Debian/Ubuntu systems with a graphical session. Install
the native player dependencies, Rust, and command-line tools first:

```sh
sudo apt update
sudo apt install -y \
  build-essential pkg-config curl \
  libgtk-3-dev libwebkit2gtk-4.1-dev \
  libssl-dev libxdo-dev \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good \
  gstreamer1.0-plugins-bad gstreamer1.0-libav \
  mpv yt-dlp uv
```

Install Rust if `cargo` is missing, then build ytmuse:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
git clone https://github.com/qintmb/ytmuse.git
cd ytmuse
cargo build --release -p ytmuse-tui
install -Dm755 target/release/ytmuse "$HOME/.local/bin/ytmuse"
ytmuse
```

Add `~/.local/bin` to `PATH` if the `ytmuse` command is not found. Playback
uses the Linux WebKitGTK player and requires an active desktop session.
The macOS-only `ytmuse-refresh` helper is not available on Linux yet.

## Updating

Open Settings and choose `Verificar`. When a compatible stable GitHub Release
exists, the row changes to `Atualizar <version>`. Select it to download the
matching binary, verify its SHA-256 digest, replace the installed binary, and
restart ytmuse. If no platform asset exists, use the [Release page](https://github.com/qintmb/ytmuse/releases) manually.

Updates replace only the ytmuse binary. Runtime dependencies such as `mpv`,
`yt-dlp`, and WebKitGTK remain managed by the platform installer.

## Commands

```sh
ytmuse                         # open TUI
ytmuse play "daft punk"        # search and play
ytmuse pause
ytmuse next
ytmuse vol 40
ytmuse status --json
ytmuse off                     # stop service
```

Supported commands include `play`, `pause`, `toggle`, `stop`, `next`, `prev`,
`like`, `dislike`, `vol`, `seek`, `status`, `queue`, `login`, `on`, and `off`.

## Build from source

Requires Rust. The terminal package is `ytmuse-tui` and produces the `ytmuse`
binary.

```sh
cargo build --release -p ytmuse-tui
./target/release/ytmuse
```

## Platform notes

### macOS

- Install `mpv` and `yt-dlp` with Homebrew.
- Playback uses mpv JSON IPC and yt-dlp stream extraction.
- Brave cookie refresh uses `uv run` and `browser-cookie3`.
- Private or region-restricted playback may need a future yt-dlp cookie-file adapter.

### Linux

Install WebKitGTK, GTK3, and GStreamer runtime packages before building.
Playback requires an active graphical session.

### Windows

The existing WebView2 player remains available. Windows installation helpers
are retained for the platform build.

## Development

```sh
cargo test -p ytmuse-tui
```

The fake player is available for service tests and debugging.

## Privacy

ytmuse stores settings and cookies locally. It connects to YouTube Music for
content and API data, and optionally to the local Discord client for Rich
Presence. Cookie values are not written to logs.

## License

[GPL-3.0](LICENSE)
