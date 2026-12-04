# Contributing to Android UI MCP Server

## Prerequisites

- Rust stable via rustup (on macOS also the `aarch64-apple-darwin` and `x86_64-apple-darwin` targets)
- Node.js 20+
- Android SDK with `cmdline-tools/latest`, `platform-tools` and `emulator`
- Java 17+ for Android emulator tooling

## Project structure

- `crates/mcp-server/` — transport-neutral Rust domain library (82 MCP tools)
- `crates/android-mcp-proxy/` — thin stdio ↔ TCP proxy binary
- `src-tauri/` — Tauri desktop application host
- `ui/src/` — React admin dashboard

The custom installer and `mcp-common` crate were removed. macOS distribution is
a single universal zip consumed by the private `b2bc-devkit/homebrew-tap` cask.

## Development

```bash
git clone https://github.com/b2bc-devkit/android-ui-mcp-server.git
cd android-ui-mcp-server
npm ci
npm run verify:quick
npm start
```

Before opening a pull request run:

```bash
npm run verify:quick
cargo test --workspace
```

## Release

1. Update the version in `package.json` and `src-tauri/tauri.conf.json`.
2. Update `CHANGELOG.md`.
3. Tag `vX.Y.Z`.
4. `release-macos.yml` builds `Android-UI-MCP-Server-X.Y.Z-universal.zip`,
   uploads it to the private GitHub release and updates the private Homebrew tap
   through the `b2bc-devkit-homebrew-tap-release` GitHub App. The app must stay
   installed on `b2bc-devkit/homebrew-tap`, with `BREW_TAP_APP_CLIENT_ID` as a
   repo variable and `BREW_TAP_APP_PRIVATE_KEY` as a repo secret.

Issues: https://github.com/b2bc-devkit/android-ui-mcp-server/issues
