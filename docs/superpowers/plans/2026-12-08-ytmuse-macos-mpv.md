# ytmuse macOS mpv Integration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Build `ytmuse`, a macOS terminal YouTube Music client using YTune's TUI and ytkew's mpv/yt-dlp playback path.

**Architecture:** Keep YTune's TUI, service, InnerTube API, and Unix-socket protocol. Replace the unsupported macOS hidden-WebView player with an mpv JSON-IPC adapter, while preserving existing Windows/Linux player modules. Add a local Brave-cookie refresh helper based on the installed `ytkew-refresh` workflow.

**Tech Stack:** Rust, Cargo workspace, ratatui, crossterm, mpv JSON IPC, yt-dlp, UV, browser-cookie3, Unix sockets.

**Spec:** `docs/superpowers/specs/2026-12-08-ytmuse-design.md`

## Global Constraints

- Rust remains the application language.
- `mpv` and `yt-dlp` are external macOS runtime dependencies.
- Credential files use mode `0600`.
- Logs never contain cookie values.
- Existing YTune IPC remains the TUI/service boundary.
- Preserve GPL notices from YTune and ytkew.

## Review Focus

- Missing `mpv` or `yt-dlp`: show an actionable error before playback.
- Stale/dead mpv IPC socket: remove only ytmuse's socket and reconnect safely.
- Empty or malformed cookie file: continue anonymous browsing without logging secrets.
- Terminal resize/art protocol differences: retain YTune fallback rendering.
- mpv EOF/error events: update YTune state without wedging the service.

### Task 1: Rebrand and baseline

**Files:**
- Modify: `Cargo.toml`, package metadata, README references.
- Create: baseline macOS build/test checks under `scripts/`.

**Interfaces:** Preserve existing YTune package names internally until the player adapter is stable; expose project name as `ytmuse` in user-facing text.

- [ ] Write a failing baseline test proving the new project label and macOS target path.
- [ ] Run the focused test and confirm failure.
- [ ] Make the smallest metadata/label changes.
- [ ] Run focused tests and `cargo test -p ytune-tui`.

### Task 2: Cookie-file auth adapter

**Files:**
- Create: `tools/ytmuse-refresh`.
- Modify: `crates/ytune-core/src/innertube/mod.rs` or the existing API startup path.
- Test: `scripts/check-cookie-auth.sh` or Rust unit tests for parsing and permissions.

**Interfaces:** `load_cookie_header(path: &Path) -> Result<HashMap<String, String>, AuthError>`; no cookie value enters logs.

- [ ] Write tests for valid `name=value;` input, empty input, duplicate names, and mode `0600`.
- [ ] Run tests and confirm failure.
- [ ] Implement UV-based Brave extraction and safe file write.
- [ ] Load `~/Library/Application Support/ytmuse/cookie.txt` for InnerTube.
- [ ] Run tests and verify no secret output.

### Task 3: mpv player adapter

**Files:**
- Create: `apps/ytune-tui/src/player/mpv.rs`.
- Modify: `apps/ytune-tui/Cargo.toml`, `apps/ytune-tui/src/player/mod.rs`.
- Test: `apps/ytune-tui/src/player/mpv.rs` unit tests and a fake IPC harness.

**Interfaces:** `MpvPlayer::start`, `load(video_id)`, `command`, `reload`, `shutdown`; emit the existing YTune player event JSON shape.

- [ ] Write fake-socket tests for JSON command serialization and EOF/error mapping.
- [ ] Run tests and confirm failure.
- [ ] Port only ytkew's mpv process lifecycle and JSON IPC behavior.
- [ ] Add macOS selection with `#[cfg(target_os = "macos")]`; keep existing platforms unchanged.
- [ ] Detect missing executables and return actionable errors.
- [ ] Run unit tests and fake-player tests.

### Task 4: Service integration

**Files:**
- Modify: `apps/ytune-tui/src/player/mod.rs`, `apps/ytune-tui/src/effects.rs`, `apps/ytune-tui/src/app/playback.rs`, `apps/ytune-tui/src/service/server.rs`.
- Test: existing playback/session snapshots plus macOS integration smoke test.

**Interfaces:** Existing `PCmd`, `Effect::Player`, `PlayerState`, and Unix-socket protocol remain stable to the TUI.

- [ ] Add failing tests for load, pause, seek, volume, and service restart.
- [ ] Run tests and confirm failure.
- [ ] Wire mpv events into existing `Now` state.
- [ ] Map unsupported WebView operations to explicit no-op/status messages.
- [ ] Preserve service-owned playback after TUI exit.
- [ ] Run all TUI tests and smoke test with `YTUNE_FAKE_PLAYER=1`.

### Task 5: Packaging and verification

**Files:**
- Modify: `README.md`.
- Create: `docs/macos.md`, `scripts/check-macos-prereqs.sh`.

- [ ] Document Homebrew prerequisites and `ytmuse-refresh`.
- [ ] Verify `cargo fmt --check`, `cargo test`, and `cargo clippy -- -D warnings`.
- [ ] Verify manual flow: search, play, pause, seek, close TUI, reopen TUI, stop service.
- [ ] Record known limitations: `yt-dlp` breakage, no macOS spectrum, external mpv dependency.
