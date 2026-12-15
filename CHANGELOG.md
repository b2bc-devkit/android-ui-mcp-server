# Changelog

All notable changes to the Android UI MCP Server are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [3.2.7] — 2026-12-15

### Changed
- **Scoop bucket manifest generation.** The release pipeline now writes the
  scoop-bucket manifest in the official ScoopInstaller/Extras layout —
  `architecture.64bit` url/hash blocks, bare hex digests, the Extras field
  ordering and the object form of the `github` checkver — so the manifest can
  be submitted upstream without reformatting. Installation behavior is
  unchanged; the generated manifest was validated against the Scoop schema,
  `scoop download` and `checkver`.
- **Documentation.** All 12 README translations now link the package's
  scoop.sh search listing from the Windows (Scoop) installation section.

## [3.2.6] — 2026-12-13

### Fixed
- **Wireless pairing and connecting on macOS.** The macOS binary now embeds
  its bundle identity (`Info.plist` with `CFBundleIdentifier`,
  `NSBonjourServices` and `NSLocalNetworkUsageDescription`) into the Mach-O
  `__TEXT,__info_plist` section at link time. Without a bundle identity
  macOS Local Network privacy cannot even render the consent prompt for a
  bare executable and fail-closes all LAN traffic of the app and the ADB
  server it spawns, so pairing, connecting and mDNS discovery silently died
  with "No route to host". The first network access now surfaces the consent
  prompt, and the grant is keyed by bundle identifier so it survives
  package-manager upgrades.

### Changed
- **Wireless wizard failure guidance.** The pairing-endpoint-unreachable and
  connect-failed recovery cards now point macOS users at System Settings →
  Privacy & Security → Local Network in all 12 locales, and the installation
  documentation explains the Local Network permission in all 12 README
  translations.

## [3.2.5] — 2026-12-12

### Added
- **Resilient wireless pairing orchestration.** The wireless-debugging wizard
  now tracks QR and manual pairing as a structured backend state machine,
  correlates pair/connect endpoints through mDNS and ADB metadata, discards
  stale asynchronous results and coordinates automatic ADB recovery instead of
  racing user actions.
- **Localized inline recovery in the wireless wizard.** QR, manual pairing and
  connect steps surface persistent, actionable failure cards with retry
  behavior in all 12 locales for incorrect pairing codes, dropped pairing
  connections, unreachable endpoints, discovery timeouts, ADB server faults
  and devices that fail to come online.

### Fixed
- **Wireless setup and device lifecycle reliability.** Pairing/connect
  attempts no longer race stale discovery or blocking `adb` results,
  post-pair endpoint discovery and ADB server recovery are more robust, and
  shutdown/session cleanup handles failure paths more safely.
- **Linux emulator process cleanup** no longer mistakes thread entries for
  processes or passes unsafe process identifiers to external kill fallbacks.

### Changed
- **Documentation translations synchronized.** All README translations now
  mirror the current installation, update and CI documentation.

## [3.2.4] — 2026-12-05

### Changed
- **Dependency refresh across the stack.** Rust 1.100.1, Tauri 2.13,
  vite 8.4, Ant Design 6.7, vitest 5 and the transitive Cargo/npm trees,
  including the new `icon_templated` tray API on macOS. No user-facing
  behavior change intended.

## [3.2.3] — 2026-12-05

### Added
- **Complete uninstall through the installing package manager.** The update
  control popover now offers a confirmed Uninstall action that quits the app
  and hands removal to a detached helper: on macOS it stops the Homebrew
  service first so launchd cannot relaunch the exiting app, then uninstalls
  the formula; on Windows it waits for the app to exit, terminates leftover
  `android-mcp-proxy` processes and runs `scoop uninstall`. Both paths remove
  the application data directory.
- **The update control shows the installed version** as a version chip in the
  top bar, with per-phase icons and the details popover; once an update is
  staged it still becomes the prominent Restart to Update button.

## [3.2.2] — 2026-12-04

### Added
- **Automatic updates on Windows through Scoop.** The update check refreshes
  the bucket and compares the newest manifest version; because Scoop refuses
  to upgrade an application whose processes are running, the upgrade itself is
  staged: choosing "Restart to update" spawns a detached PowerShell helper
  that waits for the app to exit, terminates leftover `android-mcp-proxy`
  processes, runs `scoop update`, verifies the outcome and relaunches the app
  through the version-independent `current` junction. A failed upgrade is
  reported on the next launch instead of looping silently.

### Fixed
- MCP client configurations on Windows now point at `android-mcp-proxy.exe`
  through the Scoop `current` junction, so they keep working across version
  upgrades instead of pinning the versioned install directory or falling back
  to a bare PATH lookup.

## [3.2.1] — 2026-12-04

### Changed
- **macOS distribution pivoted from a cask-installed `.app` bundle to a
  Homebrew formula shipping bare universal binaries.** Homebrew propagates
  macOS quarantine attributes only for casks, and quarantined executables
  hang in dyld when spawned directly — which broke `android-mcp-proxy` for
  every MCP client on fresh cask installs. Formula binaries are not
  quarantined; tray icon, docs and README are embedded at compile time, so
  the `.app` bundle was only packaging shell. `brew services` now provides
  login autostart. Cask users migrate with
  `brew uninstall --cask android-ui-mcp-server` followed by a formula
  install.
- **License switched to GPL-3.0-or-later** and all repositories
  (application, Homebrew tap, Scoop bucket) are now public — no GitHub
  authentication is needed to install or update.

### Added
- **Windows distribution through Scoop** — the release pipeline builds
  `Android-UI-MCP-Server-<version>-windows-x64.zip` with both executables
  and publishes the `b2bc-devkit/scoop-bucket` manifest.
- `android-mcp-proxy --version` for formula test blocks and diagnostics.

### Fixed
- Update detection now recognizes `brew services` launches: launchd executes
  the app through the stable `/opt/homebrew/opt/...` symlink rather than the
  Cellar path, and `current_exe` does not reliably resolve symlinks on macOS.
- Windows dist script no longer spawns `npm.cmd` directly, which throws
  EINVAL on Node.js >= 20.12.2 batch-file hardening.

## [3.1.1] — 2026-12-04

### Fixed
- **macOS release workflow** — installs the Cargo quality tools required by the
  repository's npm lifecycle scripts before `npm ci`, allowing tagged universal
  releases and Homebrew tap publication to complete on a clean GitHub runner.

## [3.1.0] — 2026-12-04

### Added
- **Automatic application updates on macOS** — Homebrew-managed installations
  now check `b2bc-devkit/homebrew-tap` in the background, download and install
  available cask updates automatically, and expose update state in the desktop
  UI.
- **Restart to Update** — once Homebrew has staged the updated app, the header
  shows a prominent restart action. Restarting performs the app's coordinated
  shutdown and relaunches the updated `/Applications` copy.
- **Localized updater UI** — updater status and actions are available in all 12
  existing UI locales; unsupported/non-Homebrew installations remain hidden and
  report a clean unsupported status through native IPC.

## [3.0.0] — 2025-01

### Added
- **100% Rust backend** — complete migration from Node.js/TypeScript to Rust.
  The MCP server is now a single native binary (`android-mcp-server`) with no
  Node.js runtime dependency.
- **Tauri desktop app** — the admin dashboard now runs in a Tauri app (replaces
  the former Electron app). Uses `tauri-plugin-single-instance` for single-window
  enforcement across multiple MCP server instances.
- **Homebrew-based macOS distribution** — the legacy custom installer was removed
  with 5-step wizard (welcome → MCP clients → scope/path → progress → finish).
  Supports both offline (embedded zip, ~177 MB) and online (download at runtime,
  ~5 MB) variants.
- **82 MCP tools** across three categories:
  - 22 ADB tools (shell, install, screenshot, logcat, WiFi, port forwarding, etc.)
  - 32 UI tools (click, swipe, getTree, OCR, image matching, clipboard, etc.)
  - 28 Playwright/WebView tools (click, eval, React tree, scroll, etc.)
- **HTTP admin UI server** (axum + socketioxide):
  - 33 REST API endpoints (`/bootstrap`, `/status`, `/health`, `/wizard/*`,
    `/control/*`, `/setup/*`, `/emulators/*`, `/tools/*/docs`, `/readme`)
  - Socket.IO real-time events (`diagnostic-snapshot`, `diagnostic-log`,
    `adb-download-progress`)
  - CORS restricted to localhost/127.0.0.1/tauri origins
  - Gzip + brotli compression for static files and API responses
  - Graceful shutdown with port file cleanup
- **Diagnostics module** — centralized snapshot/log broadcasting with
  `diagnostic-snapshot` (every 2s) and `diagnostic-log` events.
- **Scrcpy live preview** — H.264 video streaming + touch input via ADB reverse
  tunnel. Binary control message encoders for touch, back, scroll, keycode.
- **Emulator manager** — AVD creation, start/stop/rename/delete, system image
  listing with API level/label/installed status, device profile listing.
- **MCP client setup** — detects 10 AI clients (Claude Desktop, Claude Code,
  Cursor, Windsurf, VS Code, VS Code Insiders, Antigravity, Codex, Cline, Roo
  Code) with `kind` (ide/agent) and `already_configured` status.
- **WiFi wizard** — interactive pairing via QR code or manual entry, with
  real-time diagnostics. All endpoints call AdbManager (no stubs).
- **ADB download** — automatic platform-tools download with Socket.IO progress
  events. Extracts to user profile and starts ADB server.
- **12-language README** — English + 11 translations (Arabic, German, Spanish,
  French, Hindi, Japanese, Korean, Polish, Portuguese, Russian, Chinese).
- **VS 2026 Build Tools support** — CI uses `windows-2025-vs2026` runners.
- **Wireit build system** — incremental caching with content hashing.
- **Biome linter** — replaces ESLint + Prettier.
- **Trivy security scanning** — integrated into CI pipeline.

### Changed
- Architecture: TypeScript backend → Rust (`crates/mcp-server/`)
- Desktop shell: Electron → Tauri
- Build: npm scripts → Wireit + Cargo
- Linter: ESLint + Prettier → Biome
- Test runner: Vitest → (Rust tests pending — see TODO.md)
- Dead code scanner: Knip → cargo clippy + `#[allow(dead_code)]`

### Removed
- Node.js/TypeScript backend (`src/` directory — 6,036-line `index.ts` monolith)
- Electron desktop shell
- Knip configuration (`knip.json`)
- Vitest test runner and all TS test files
- npm publishing guide (`public/npm/`)
- OCR trained data file (`eng.traineddata` — OCR now uses built-in engine)
- Stale environment variables: `ADB_WIFI_STARTUP_PROMPT`, `ADB_WIFI_FORCE_PROMPT`,
  `ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`, `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS`
  (WiFi is now configured through the wizard UI)

### Security
- CORS restricted to localhost/127.0.0.1/tauri origins (was wide open)
- HTTP server binds to `127.0.0.1` only (no external access)
- CSP tightened: removed `unsafe-eval` from script-src
- ADB shell tool: command injection is by design (AI agent tool), documented
- Note: No authentication or rate limiting on the HTTP server (localhost-only
  by design — see TODO.md for future hardening options)
- **Security audit V1–V31**: 116 bugs fixed across 31 verification passes.
  Categories: command injection, path traversal, race conditions (TOCTOU),
  resource leaks, error handling, type safety (serde camelCase), cross-platform
  binary paths, input validation, state-after-unmount guards, dead code.
  Final state: 0 clippy warnings, 0 lint errors, 0 trivy vulnerabilities,
  0 tsc errors, 0 TODO/FIXME, 0 `any` types, 0 `unsafe` (outside Win32 FFI).

## [2.0.0] — 2024

### Added
- TypeScript backend with 82 MCP tools
- Electron desktop shell
- WiFi pairing wizard
- Scrcpy live preview
- Playwright/WebView tools (28)
- OCR support
- 12-language README

## [1.0.0] — 2024

### Added
- Initial release
- ADB tools (22)
- UI tools (32)
- MCP stdio transport
- HTTP admin UI
