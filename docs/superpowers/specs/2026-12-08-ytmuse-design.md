# ytmuse Design

## Intent

`ytmuse` combines YTune's polished terminal interface and service model with ytkew's macOS-compatible audio path: `mpv` plus `yt-dlp`. It should feel like YouTube Music in a terminal while avoiding a native GUI or a macOS WebView.

## Goals

- Run the TUI on macOS Terminal.app and iTerm2.
- Keep YTune navigation, search, library, queue, lyrics, cover art, themes, and keyboard flow.
- Keep playback alive in a background service after the TUI closes.
- Use mpv JSON IPC for playback, seeking, volume, buffering, and track transitions.
- Reuse the existing Brave cookie refresh workflow without exposing cookie values in logs.
- Preserve anonymous search when credentials are absent.

## Non-goals

- Native macOS app, tray icon, menu bar app, or WebView player.
- Reimplementing audio decoding.
- Copying ytkew's whole UI, API model, or platform integrations.
- Automatically extracting or storing browser secrets beyond the existing local cookie-file workflow.

## Constraints

- Rust remains the application language.
- `mpv` and `yt-dlp` remain external runtime dependencies on macOS.
- Credential files use mode `0600`; logs contain counts/status only, never cookie values.
- Existing YTune IPC remains the TUI/service boundary.
- GPL notices from YTune and ytkew remain in the project.

## Approaches

1. Port YTune's hidden WebView player to WKWebView. Rejected: AppKit run-loop and GUI-session work adds the largest risk for a terminal-only product.
2. Port YTune's UI into ytkew. Rejected: duplicates YTune's service, state, and UI integration work.
3. Keep YTune as the base and replace its player backend with ytkew's mpv backend. Chosen: smallest change surface and best macOS fit.

## Design

The TUI continues to emit `PCmd` actions. A macOS-capable player adapter maps those actions to mpv JSON IPC. mpv resolves YouTube Music video IDs through yt-dlp, owns audio decoding, and reports state back as the existing player events. The YTune service owns the adapter and queue; the TUI remains a client.

The cookie adapter reads the existing header file at `~/Library/Application Support/ytmuse/cookie.txt`. A new `ytmuse-refresh` helper follows the installed `ytkew-refresh` script, uses UV to run `browser-cookie3`, writes a `0600` file, and reports only status. Existing ytkew cookie data is never copied automatically.

First delivery targets a working macOS playback path and regression tests. Gapless prefetch, library auth, and richer macOS packaging follow only after the minimal play/pause/seek path is verified.
