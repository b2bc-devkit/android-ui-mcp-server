# AGENTS.md

Notes for AI agents and humans working in this repository.

## Architecture

**Native Tauri application with a Rust backend. No HTTP server, no Socket.IO,
no daemon, no custom installer. The Tauri app IS the backend.**

AI clients spawn `android-mcp-proxy` (stdio), which bridges to the singleton
Tauri app over authenticated localhost TCP. The React frontend uses only
Tauri IPC (`invoke` and `Channel`).

Crates:

- `crates/mcp-server/` — domain library: MCP protocol, 82 tools, ADB, emulator,
  scrcpy, WebView/CDP, diagnostics, setup, process helpers and MCP-client detection.
- `crates/android-mcp-proxy/` — tiny stdio ↔ TCP proxy binary; no domain logic.
- `src-tauri/` — Tauri desktop app adapter: commands, tray, lifecycle, windowing.

`crates/mcp-common/` and `installer/` no longer exist. Do not reintroduce them.
The distributable artifacts are bare binaries — there is no `.app` bundle
and no installer. Everything the app needs at runtime (tray icon, docs,
README) is embedded at compile time:

- macOS: `Android-UI-MCP-Server-<version>-macos-universal.tar.gz` with
  universal `android-ui-mcp-server` + `android-mcp-proxy` at the root
- Windows: `Android-UI-MCP-Server-<version>-windows-x64.zip` with both
  `.exe` files at the root

## Build and verification

```bash
npm run build          # UI + lint + security + Rust quality gates
npm run verify:quick   # gates + tests, no release builds
npm run verify         # gates + tests + release builds
npm run build:ui       # vite UI build
npm run build:rust     # mcp-server library + android-mcp-proxy release build
npm run build:tauri    # Tauri app release build
npm run dist:macos     # universal Homebrew zip in release/
npm start              # run Tauri app in release mode
```

Mandatory before finishing: `npm run verify:quick` (the Devin Stop hook also
runs it) and fix all failures. Use `npm run verify` for release-affecting work.

## Package manager releases

macOS users install the formula from `b2bc-devkit/homebrew-tap` (a formula,
not a cask — cask installs propagate quarantine xattrs that break direct
execution of unsigned binaries, which kills `android-mcp-proxy` for MCP
clients):

```bash
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
```

Windows users install from `b2bc-devkit/scoop-bucket`:

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

While the release repository is private, the tap uses
`lib/github_private_release_download_strategy.rb`, which resolves credentials
at download time via `HOMEBREW_GITHUB_API_TOKEN`, GitHub CLI, or Keychain.

Local release flow:

```bash
npm run dist:macos
# clone b2bc-devkit/homebrew-tap next to this repo or pass --tap-dir
node scripts/publishBrew.mjs --tap-dir /path/to/homebrew-tap
```

`.github/workflows/release.yml` builds both artifacts on `v*` tags and publishes the tap and bucket.
CI uses the org-owned GitHub App `b2bc-devkit-homebrew-tap-release` to update
the tap. The app is installed only on `b2bc-devkit/homebrew-tap` with contents
write access. `BREW_TAP_APP_CLIENT_ID` is a repo Actions variable and
`BREW_TAP_APP_PRIVATE_KEY` is a repo Actions secret; the workflow exchanges
them for a one-hour installation token scoped to the tap repository.

## Conventions

- One MCP tool struct per file; register centrally in `tools/registry.rs`.
- Frontend/backend communication only through Tauri native IPC.
- Keep the app tray-only at startup; create the WebView lazily.
- Do not commit secrets or signing certificates.
- Repository URLs use `b2bc-devkit/android-ui-mcp-server`.
