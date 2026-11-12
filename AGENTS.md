# AGENTS.md

Notes for AI agents (and humans) working in this repository.

## Architecture

**Native Tauri application with pure Rust backend. No HTTP server, no
Socket.IO, no daemon. The Tauri app IS the backend.**

The application uses a **single-process Tauri architecture** with native IPC:

- `android-ui-mcp-server` — a Tauri desktop app that owns all shared state
  (MCP listener, ADB, emulator cache, diagnostics, scrcpy, tool registry).
  The React frontend communicates with the backend exclusively via Tauri's
  native IPC (`invoke` + `Channel<UiEvent>`).
- `android-mcp-proxy` — a tiny standalone binary that AI clients spawn per
  session. It bridges stdio ↔ authenticated localhost TCP to the Tauri app.
  It contains NO domain logic, NO ADB, NO tool registry — just byte forwarding.

```text
AI clients (Claude, Cursor, Windsurf, …)
  └─ android-mcp-proxy (stdio, one lightweight process per client)
       └─ authenticated localhost TCP
            └─ android-ui-mcp-server (singleton Tauri app)
                 ├─ AppRuntime: ToolRegistry + Diagnostics + EmulatorCache + Scrcpy
                 ├─ MCP TCP listener (JSON-RPC over 127.0.0.1)
                 ├─ invoke: short request/response FE → BE
                 ├─ Channel<UiEvent>: one event stream BE → FE
                 ├─ Channel<Vec<u8>>: binary live preview stream
                 └─ tray + lifecycle + graceful shutdown
```

### Crates

- `crates/mcp-server/` — the domain library (MCP protocol, tools, ADB,
  emulator, scrcpy, diagnostics, app events). No Tauri/Axum/Socket.IO deps.
- `crates/mcp-common/` — shared types and utilities.
- `crates/android-mcp-proxy/` — thin stdio ↔ TCP proxy binary.
- `src-tauri/` — the Tauri desktop app (adapter layer: commands, tray, lifecycle).

All MCP tools follow a **struct-based** convention:
- Each tool is a struct implementing the `McpTool` trait (`crates/mcp-server/src/tools/mcp_tool.rs`).
- **One struct per file**, file name = tool name (snake_case), e.g. `click.rs` → tool name `ui_click`.
- Tools are registered centrally in `crates/mcp-server/src/tools/registry.rs`.
- 82 tools total across three categories:
  - `crates/mcp-server/src/tools/adb/` — 22 ADB tools (shell, install, screenshot, logcat, WiFi, port forwarding, etc.)
  - `crates/mcp-server/src/tools/ui/` — 32 UI tools (click, swipe, getTree, OCR, image matching, clipboard, etc.)
  - `crates/mcp-server/src/tools/pw/` — 28 Playwright/WebView tools (click, eval, React tree, scroll, etc.)

```
crates/
├── mcp-common/                # Shared crate (types, constants, client detection)
│   └── src/
│       ├── lib.rs             # Re-exports
│       ├── detect.rs          # MCP client detection (Claude, Cursor, Windsurf, etc.)
│       └── registry.rs        # Tool definition types
├── mcp-server/                # Domain library (no Tauri/HTTP/Socket.IO)
│   ├── Cargo.toml             # Dependencies (tokio, adb_client, reqwest, image, etc.)
│   └── src/
│       ├── lib.rs             # Library root — module declarations + lint config
│       ├── app_event.rs       # AppEvent enum + broadcast bus (transport-neutral)
│       ├── json_rpc.rs        # Generic JSON-RPC 2.0 handler (stdio + TCP)
│       ├── daemon.rs          # MCP TCP listener + discovery file + auth handshake
│       ├── diagnostics.rs     # Diagnostics + Snapshot + event bus publisher
│       ├── adb/               # ADB manager (adb_client crate wrapper)
│       ├── emulator/          # AVD manager + EmulatorCache (broadcast-based)
│       ├── playwright/        # Playwright controller (CDP-based, custom protocol)
│       ├── scrcpy/            # Scrcpy Live Preview (H.264 streaming + touch input)
│       ├── setup/             # MCP client setup (config file writing)
│       ├── tools/             # All 82 MCP tool implementations
│       │   ├── mcp_tool.rs    # McpTool trait
│       │   ├── registry.rs    # Central registration
│       │   ├── adb/           # 22 ADB tool structs
│       │   ├── ui/            # 32 UI tool structs
│       │   └── pw/            # 28 Playwright/WebView tool structs
│       └── webview/           # WebView session manager (CDP bridge via ADB)
└── android-mcp-proxy/         # Thin stdio ↔ TCP proxy (no domain logic)
    └── src/main.rs            # Reads discovery file, connects to Tauri app, bridges bytes
```

```
src-tauri/                     # Tauri desktop app (the backend host)
├── Cargo.toml                 # Rust deps (tauri, tauri-plugin-single-instance, base64)
├── tauri.conf.json            # Tauri config (window, CSP, frontendDist, resources)
├── tauri.macos.conf.json      # macOS-only override — bundle.targets=["app"] so macOS builds produce the .app
├── capabilities/default.json  # Tauri v2 permissions (core:default + window show/hide/focus)
└── src/
    ├── main.rs                # Entry point — windows_subsystem attribute + run()
    ├── lib.rs                 # Tauri app builder + tray menu + MCP host start + lifecycle
    └── commands.rs            # AppRuntime + all #[tauri::command] handlers + UiEvent mapping
```

```
ui/src/                        # React frontend (TypeScript — loaded by Tauri WebView)
├── App.tsx                   # Root component — wires hooks + components
├── nativeClient.ts           # Single source of @tauri-apps/api imports (invoke + Channel)
├── types.ts                  # Shared types (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                     # Internationalization (12 languages)
├── hooks/                    # React hooks (one file per concern)
│   └── useUiEvents.ts        # Subscribes to Channel<UiEvent> + gap detection → resync
├── components/               # UI components (one component per file)
│   └── LivePreviewSection.tsx # Native Channel<Vec<u8>> live preview (no WebSocket)
└── utils/                    # Pure helpers (no React dependency)
```

```
installer/                    # Custom Tauri/Rust installer (Windows .exe / macOS .app+.dmg)
├── src/                      # React frontend — 5-step wizard (welcome → MCP clients → path → progress → finish)
│   ├── App.tsx               # Wizard component with step state management
│   └── styles.css            # Dark theme CSS
└── src-tauri/
    ├── Cargo.toml            # Rust deps (tauri, zip, winreg, sha2, reqwest for online)
    ├── tauri.conf.json       # Tauri config (window, CSP, resources)
    └── src/
        ├── main.rs           # Entry point — --uninstall flag check, else launches GUI
        ├── lib.rs            # Tauri app builder + command handlers
        ├── adb.rs            # Detect ADB (PATH + known locations) + install via
        │                     # brew/winget/pkexec package manager, zip download fallback
        ├── detect.rs         # Kill running instances + find/uninstall old versions
        ├── extract.rs        # Zip extraction with progress events
        ├── mcp_clients.rs    # Detect 11 MCP clients (Claude, Cursor, Windsurf, Devin, etc.)
        ├── shortcuts.rs      # Create Desktop + Start Menu .lnk shortcuts
        ├── registry.rs       # Write/remove uninstall registry entries
        ├── setup_runner.rs   # Write MCP client config files (Rust, no Node.js)
        ├── install.rs        # Main install orchestration
        ├── privilege.rs      # UAC elevation + resumed install request handling
        ├── scope.rs          # Current-user/all-users paths and CLI scope parsing
        ├── uninstall.rs      # Rust uninstaller logic (--uninstall --silent)
        └── download.rs       # Online variant: download zip from GitHub Releases
```

## Tauri Desktop App

The application is a **Tauri v2 desktop app** that IS the backend. There is no
separate HTTP server, daemon, or standalone binary. The Tauri app
(`src-tauri/src/lib.rs`) starts the MCP TCP listener, owns all shared state
(`AppRuntime`), and serves the React frontend via Tauri's native WebView.

AI clients spawn `android-mcp-proxy` (a tiny stdio ↔ TCP bridge), which connects
to the Tauri app's MCP TCP listener via authenticated localhost TCP. The proxy
contains no domain logic — it just forwards bytes.

### Native IPC contract

The frontend communicates with the backend exclusively via:
- **`invoke`** — short request/response commands (e.g. `get_bootstrap`,
  `ui_command`, `inject_touch`, `start_live_preview`).
- **`Channel<UiEvent>`** — one typed event stream for all push updates
  (snapshots, logs, ADB progress, emulator updates, install progress, server
  state). The frontend subscribes once via `subscribe_ui_events` and handles
  all events through a single reducer with gap detection.
- **`Channel<Vec<u8>>`** — a separate binary channel for live preview H.264
  frames (base64-encoded through Tauri's JSON IPC layer).

No `fetch`, `WebSocket`, `socket.io-client`, or global Tauri event bus.

### Single-instance lock

The Tauri app uses `tauri-plugin-single-instance` to ensure only **one**
instance runs. Subsequent launches focus the existing window and quit.

### Tray + lifecycle

The app has a system tray with `Show`, `Hide`, `MCP: running` (status),
`Restart MCP`, and `Quit`. Closing the window hides it (close-to-tray); only
explicit `Quit` triggers a coordinated shutdown: cancel all tasks, stop
scrcpy sessions, remove discovery files, then `app.exit(0)`. The global ADB
server is NOT killed — only resources started by this app.

The app is **tray-only at startup**: `setup()` does NOT create the main
WebView window. The window (`"create": false` in `tauri.conf.json`) is built
lazily by `show_main_window` on the first request to show it — tray `Show`,
tray left-click, or a second-instance launch (`tauri-plugin-single-instance`).
`create_main_window` attaches the close-to-tray handler, so it applies to the
lazily created window too. On macOS the activation policy is set to
`Accessory`, so there is no Dock icon.

On macOS the tray uses a **template icon**
(`src-tauri/icons/tray-icon-template.png` — monochrome alpha mask of the
robot, embedded via `include_bytes!` and loaded with
`tauri::image::Image::from_bytes`, which requires the `image-png` feature on
the `tauri` dependency). `icon_as_template(true)` lets macOS render it
black/white to match the menu bar; the colored app icon has a fully opaque
navy background and would render as a solid blob. Other platforms keep
`app.default_window_icon()`.

Note: on notched MacBooks macOS hides status items that don't fit in the
menu bar — the item exists and responds to clicks, but is invisible. When
this happens, relaunching the app shows the window via
`tauri-plugin-single-instance`.

The only exception is the e2e suite: when `ANDROID_MCP_E2E_CDP_PORT` is set,
the window is created eagerly in `setup()` with WebView2
`--remote-debugging-port` so Playwright can attach over CDP.

Heavy frontend sections are code-split with `React.lazy` + `Suspense`:
the xterm console (`@xterm/*`), live preview
(`@yume-chan/scrcpy-decoder-webcodecs`) and markdown (`react-markdown` +
`remark-gfm`) are loaded on first render of their section, not at startup.

```
npm start              # build + run Tauri app in release mode
                       # (cargo run --release -p android-ui-mcp-server-app)
```

## Build

All build steps use [Wireit](https://github.com/google/wireit) for incremental
caching with content hashing. Each task declares its `files` (inputs) and
`output` (artifacts) so Wireit skips tasks whose inputs haven't changed.

```
npm run build              # quality gates only (Wireit-cached):
                            #   vite build (UI) + lint:check + trivy-scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
                            # Uses cross-env WIREIT_LOGGER=metrics — shows each command + timing summary

npm run verify             # FULL verification (Wireit-cached) — chains:
                            #   build (all quality gates)
                            #   + build:rust + build:tauri + build:installer (release builds)
npm run verify:quick       # fast verification — all gates + tests +
                            #   cargo check on the installer workspace,
                            #   WITHOUT the three release builds

npm run build:ui           # only build the admin UI bundle (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (domain lib + proxy)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (Tauri app)
npm run build:installer    # cargo build --release --manifest-path installer/src-tauri (installer)
npm run build:wireit       # internal wireit entry point (called by build via cross-env)
npm run clean              # remove .wireit/ cache
npm run lint:check        # lint + format check (errors only, blocking gate)
npm run lint:fix          # auto-fix all safe lint + format issues
npm run lint         # lint only (all severities)
npm run lint:fix       # format all files in-place
npm run test:e2e           # build:rust (Wireit) + Playwright e2e tests (API + dashboard + MCP TCP)
npm start                  # build + run Tauri app in release mode
```

### Windows installer build (Wireit-cached)

```
npm run dist:tauri:offline    # full offline installer (~177 MB, embedded zip)
npm run dist:tauri:online     # online installer (~5 MB, downloads zip at runtime)
npm run dist:tauri:fast       # fast dev build (debug profile)
npm run dist:tauri:finalize   # copy installer exe to release/ with version name
npm run build:rust            # cargo build --release -p mcp-server (Rust backend binary)
npm run build:tauri           # cargo build --release -p android-ui-mcp-server-app (Tauri app)
```

### Rust quality, profiling and analysis tools

```
npm run setup:rust-tools   # cross-platform bootstrap — installs all tools below
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, tauri-cli, nightly toolchains
                            #  for dylint/miri; on macOS also ensures the
                            #  aarch64 + x86_64 apple-darwin Rust targets)

# Blocking gates (run by `npm run build` via wireit):
npm run cargo:fmt          # cargo fmt --check (formatting)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (advisories, bans, licenses, sources)
npm run cargo:machete      # cargo machete (unused dependencies)

# Nightly-only gates (separate rust-analysis.yml CI workflow):
npm run cargo:dylint       # company custom lints (nightly-2026-04-16)
npm run cargo:miri         # memory-safety / UB detection (nightly)
npm run cargo:nightly      # both: cargo:dylint + cargo:miri (Wireit-cached)

# Coverage gate (on demand / CI — requires cargo-llvm-cov + llvm-tools):
npm run test:coverage            # llvm-cov both workspaces, fail unless 100% lines
npm run test:coverage:main       # main workspace only
npm run test:coverage:installer  # installer workspace only (Windows)
# scripts/check-coverage.mjs also accepts pre-generated LCOV paths:
#   node scripts/check-coverage.mjs target/llvm-cov-main.lcov [installer.lcov]
# Test doubles live in mcp-server's `testutil` module (cfg(test) or the
# `test-util` feature): FakeAdb (in-process ADB server), EnvGuard (env vars).

# Benchmarks (on demand):
npm run bench              # criterion CPU benchmarks
npm run bench:baseline     # save baseline as "main"
npm run bench:compare      # compare against "main" baseline
npm run bench:callgrind    # gungraun (Callgrind) instruction-count benchmarks
npm run bench:callgrind:baseline
npm run bench:callgrind:compare

# Profiling (on demand):
npm run profile:flamegraph # CPU flamegraph (requires cargo-flamegraph)
npm run profile:samply     # CPU sampling profiler (requires samply)
npm run profile:dhat       # heap profiling (feature dhat-heap)
```

### Windows installer build

```
npm run dist:tauri:offline    # full offline installer (~177 MB, embedded zip)
npm run dist:tauri:online     # online installer (~5 MB, downloads zip at runtime)
npm run dist:tauri:fast       # fast dev build (debug profile)
npm run build:rust            # cargo build --release -p mcp-server (Rust backend binary)
npm run build:tauri           # cargo build --release -p android-ui-mcp-installer (Tauri app)
```

See the [Windows Installer](#windows-installer) section below for details.

### macOS bundle build

```
npm run setup:rust-tools   # one-time: installs cargo-tauri + both Apple targets
cargo tauri build --target universal-apple-darwin --bundles app,dmg
                           # universal .app + .dmg → src-tauri/target/universal-apple-darwin/release/bundle/

npm run dist:macos         # macOS Setup installer (.app + .dmg of the
                           # installer GUI) — see "macOS installer build" below
```

`tauri.conf.json` `bundle.targets` lists only Windows installers (`nsis`,
`msi`), so on macOS the platform override `src-tauri/tauri.macos.conf.json`
replaces it with `["app"]` — a plain `cargo tauri build` produces the `.app`
needed by `dist:macos`; pass `--bundles app,dmg` explicitly to also get the
`.dmg` installer. Requires
`aarch64-apple-darwin` + `x86_64-apple-darwin` Rust targets — both are
provisioned by `setup:rust-tools` on macOS.

The build must run under a **rustup-managed toolchain**: `cargo` on PATH has
to be the rustup shim (`~/.cargo/bin/cargo`), otherwise the x86_64 std that
rustup installed is invisible (e.g. Homebrew's `rust` formula only ships the
host target and shadows rustup when `/opt/homebrew/bin` precedes
`~/.cargo/bin` in PATH — `brew shellenv` in `.zprofile` does exactly that).
If `which cargo` doesn't point into `~/.cargo/bin`, fix PATH order or run
`rustup run stable cargo tauri build --target universal-apple-darwin`.

### Wireit build system

The build uses [Wireit](https://github.com/google/wireit) for incremental
caching. Each script in the `wireit` section of `package.json` declares its
`files` (inputs) and `output` (artifacts). Wireit computes a content hash of
all inputs and skips a script if nothing changed since the last successful run.

**Verbose logging**: `npm run build` uses `cross-env WIREIT_LOGGER=metrics` so
every run shows each command being executed plus a timing summary table at the
end. This works cross-platform (Windows, macOS, Linux) without manual env var
setup. The `build` script delegates to `build:wireit` (the actual wireit entry
point) via `cross-env` because wireit requires the script command to be exactly
`"wireit"` when a script is configured in the `wireit` section.

**Cache location**: `.wireit/` in the project root. `npm run clean` removes
both `dist/` and `.wireit/`. Wireit uses **content hashing** (not timestamps),
so `touch` alone won't invalidate the cache — you must actually change file
contents.

**Wireit config audit**: The `files` globs in each wireit task are carefully
scoped to avoid over- or under-invalidation:
- `trivy:scan` tracks `ui/src/**` (not `ui/**`) to avoid re-running when
  `ui/dist/**` changes (which happens on every `build:ui`).
- `lint:check` includes `scripts/**/*.mjs` so lint errors in scripts invalidate
  the cache.
- `build:ui` includes `ui/tsconfig.json` so tsconfig changes trigger a rebuild.
- `cargo:clippy`, `cargo:fmt`, `cargo:machete`, `cargo:dylint` track
  `crates/**/src/**/*.rs`, `src-tauri/src/**/*.rs`,
  `installer/src-tauri/src/**/*.rs` and the relevant `Cargo.toml` files so
  Rust source changes invalidate the cache.
- `cargo:deny` tracks `Cargo.toml`, `Cargo.lock`, `deny.toml` and all member
  `Cargo.toml` files so dependency or config changes trigger a re-audit.
- `build:rust` tracks `crates/mcp-common/**` and `crates/mcp-server/**` (source
  + Cargo.toml + benches + tests) and outputs `target/release/android-mcp-server*`.
- `build:tauri` tracks `crates/**`, `src-tauri/**` (source + Cargo.toml +
  tauri.conf.json + capabilities) and outputs
  `target/release/android-ui-mcp-server-app*`.
- `build:installer` tracks `installer/src-tauri/**` (source + Cargo.toml +
  tauri.conf.json + capabilities + resources) and outputs
  `installer/src-tauri/target/release/android-ui-mcp-installer*`.
- `test:e2e:wireit` depends on `build:rust` (Wireit runs the release build
  first, then Playwright) and tracks `e2e/**` + `playwright.config.ts`.
- `dist:tauri:offline:wireit` / `dist:tauri:online:wireit` / `dist:tauri:fast:wireit`
  track the full chain of inputs (scripts, Rust source, Tauri configs, UI dist)
  and output the final installer exe in `release/`.
- `verify:wireit` is an aggregate (no command) that depends on `build:wireit`
  (quality gates) + `build:rust` + `build:tauri` + `build:installer`.
- `cargo:nightly:wireit` is an aggregate (no command) that depends on
  `cargo:dylint` + `cargo:miri`.

## Windows Installer

The Windows installer is a custom **Tauri/Rust** application. It lives in
`installer/` and produces a standalone `.exe` that serves as both
the installer and the uninstaller (via `--uninstall` flag).

```
release/Android-UI-MCP-Server-Setup-<version>.exe   (~177 MB, offline)
```

### Architecture

The installer is a Tauri v2 app with a React frontend and Rust backend:

```
installer/
├── package.json              # Frontend deps (react, @tauri-apps/api, vite)
├── vite.config.ts            # Vite config (port 1420, esnext target)
├── tsconfig.json             # TypeScript config for frontend
├── index.html                # HTML entry point
├── src/                      # React frontend (wizard UI)
│   ├── main.tsx              # React root
│   ├── App.tsx               # 5-step wizard: welcome → MCP clients → path → progress → finish
│   └── styles.css            # Dark theme CSS
└── src-tauri/
    ├── Cargo.toml            # Rust deps (tauri, zip, winreg, sha2, reqwest for online)
    ├── tauri.conf.json       # Tauri config (window size, CSP; bundle.active=false)
    ├── tauri.macos.conf.json # macOS-only overrides — enables .app + .dmg bundling
    ├── build.rs              # Tauri build script (+ empty app-package.zip placeholder)
    ├── capabilities/         # Tauri v2 permissions (shell, dialog, events)
    ├── icons/                # App icons (.ico, .png)
    ├── resources/            # app-package.zip (embedded via include_bytes! for offline)
    └── src/
        ├── main.rs           # Entry point — checks --uninstall flag, else launches GUI
        ├── lib.rs            # Tauri app builder + command handlers
        ├── adb.rs            # Detect ADB (PATH + known locations) + install via
        │                     # brew/winget/pkexec package manager, zip download fallback
        ├── detect.rs         # Kill running instances + find/uninstall old versions
        ├── extract.rs        # Zip extraction with progress events
        ├── mcp_clients.rs    # Detect 11 MCP clients (Claude, Cursor, Windsurf, Devin, etc.)
        ├── shortcuts.rs      # Create Desktop + Start Menu .lnk shortcuts
        ├── registry.rs       # Write/remove uninstall registry entries
        ├── setup_runner.rs   # Write MCP client config files (Rust, no Node.js)
        ├── install.rs        # Main install orchestration (coordinates all steps)
        ├── privilege.rs      # UAC elevation + resumed install request handling
        ├── scope.rs          # Current-user/all-users paths and CLI scope parsing
        ├── uninstall.rs      # Rust uninstaller logic (--uninstall --silent)
        └── download.rs       # Online variant: download zip from GitHub Releases
```

### Build commands

```bash
# Full offline installer build (builds Rust binary + UI + Tauri installer)
npm run dist:tauri:offline

# Online installer (no bundled zip — downloads from GitHub Releases at runtime)
npm run dist:tauri:online

# Fast dev build (debug profile, no optimization)
npm run dist:tauri:fast

# macOS installer: builds main .app (universal) → app-package.zip →
# "Android UI MCP Server Setup.app" + .dmg in installer bundle output,
# copied to release/. Must be run on macOS.
npm run dist:macos

# Regenerate shortcut and Tauri icons from the master SVG
npm run icons:generate

# Build just the Rust MCP server binary
npm run build:rust

# Build just the Tauri desktop app
npm run build:tauri
```

**Prerequisites for building the Tauri installer:**
- Rust toolchain (`rustup`, `cargo`) — MSVC target (`stable-x86_64-pc-windows-msvc`)
- Visual Studio 2026 Build Tools with the "C++ build tools" workload (MSVC v145)
  - Install: `choco install visualstudio2026buildtools --package-parameters "--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended --quiet" -y`
  - VS 2022 Build Tools (MSVC v143) also works as a fallback

The `npm run dist:tauri:*` scripts use `scripts/buildTauri.mjs` as a wrapper
that automatically locates `vcvars64.bat` (prefers VS 2026, falls back to VS 2022)
and `cargo.exe`, then runs the Tauri build in a single `cmd.exe` process with
the MSVC environment set up. This avoids the need to manually run `vcvars64.bat`
before building, and prevents scoop's BusyBox `link.exe` from shadowing the MSVC linker.

**Windows Defender note:** The default `target/` directory inside the project
may cause file-lock errors (`os error 32`) when Windows Defender scans `.o`
files during compilation. Setting `CARGO_TARGET_DIR` to a temp directory
(e.g. `C:\temp\tauri-build`) avoids this. Alternatively, add a Defender
exclusion for the target directory.

### macOS installer build

The same `installer/` project builds on macOS. Bundling is enabled only for
macOS via `installer/src-tauri/tauri.macos.conf.json` (merged automatically
by `tauri build` — enables `.app` + `.dmg` targets; `bundle.active` stays
`false` for Windows so it still emits the bare `.exe`).

```bash
npm run dist:macos     # scripts/distMacos.mjs — full pipeline on macOS
```

The pipeline:
1. `cargo tauri build --target universal-apple-darwin` — builds the main
   app `.app` bundle (universal aarch64+x86_64) in
   `target/universal-apple-darwin/release/bundle/macos/`.
2. `scripts/packageApp.mjs` — on macOS zips the whole `.app` (Unix exec
   permissions preserved) + `ui/dist` + `docs` + READMEs into
   `installer/src-tauri/resources/app-package.zip`.
3. `tauri build --features offline` in `installer/` — embeds the zip via
   `include_bytes!` and bundles `Android UI MCP Server Setup.app` +
   `Android UI MCP Server Setup_<version>_aarch64.dmg` in
   `installer/src-tauri/target/release/bundle/`.
4. The `.dmg`'s `/Applications` drop-link is removed (UDZO→UDRW→UDZO round
   trip in `stripApplicationsLink`) — the installer is run from the mounted
   image, not dragged anywhere; tauri-bundler has no config to skip the link.
   The `.dmg` is then copied to `release/` alongside the Windows `.exe`.

Notes:
- `build.rs` writes a minimal empty `app-package.zip` when absent so
  `cargo check`/`cargo test` compile on a fresh checkout; real builds always
  regenerate it via packageApp.mjs first.
- `extract.rs` restores Unix file modes from the zip — required for the
  `.app`'s `Contents/MacOS` executables to stay executable.
- The dmg step (`bundle_dmg.sh`) opens a Finder window briefly to style the
  volume (Application shortcut + icon positions) and requires Automation
  permission for Finder; it fails if a same-named `.dmg` already exists in
  `bundle/macos/` (leftover artifacts are not cleaned there).

### Install flow

The installer wizard has 5 steps:

1. **Welcome** — intro screen with "Next" button
2. **MCP clients** — checkboxes for 11 detected AI tools (Claude Desktop,
   Claude Code, Cursor, Windsurf, VS Code, VS Code Insiders, Antigravity,
   Codex, Cline, Roo Code, Devin CLI). Uninstalled tools are disabled.
3. **Scope and path** — choose current-user installation under
   `%LOCALAPPDATA%\Programs` or all-users installation under `%ProgramFiles%`.
   The all-users option relaunches the installer through UAC and resumes the
   selected settings automatically.
4. **Progress** — extraction bar with live log (Tauri events from Rust backend)
5. **Finish** — success screen with "Launch now" checkbox

The Rust backend (`install.rs`) coordinates these steps:
1. Determine whether UAC is required for the selected scope or cleanup.
2. Kill running instances and remove existing application directories, shortcuts,
   and registry entries directly in Rust (`detect.rs`). No external uninstaller
   executable is invoked.
3. Get the app package zip (embedded `include_bytes!` for offline, downloaded
   for online).
4. Extract zip to the selected install path (`extract.rs`).
5. Run MCP client setup (`setup_runner.rs`) with the selected client IDs.
6. Create per-user or all-users Desktop and Start Menu shortcuts (`shortcuts.rs`).
7. Copy the current Tauri executable as the Rust uninstaller and write the
   matching HKCU or HKLM uninstall registry entry (`registry.rs`).
8. Optionally launch the application.

### Existing installation cleanup

Before extraction, `detect.rs` stops running application processes and discovers
existing current-user and all-users installations through HKCU/HKLM registry
entries and the standard install directories. Rust then removes the installation
directory, matching shortcuts, and uninstall registry entry directly. It never
launches or embeds another uninstall technology. Cleanup under `Program Files`
causes the installer to relaunch through UAC before any files are changed.

User data and MCP client configuration are preserved because cleanup is limited
to the installation directory, application shortcuts, and uninstall registry
metadata.

### Uninstaller

The same Tauri/Rust executable serves as installer and uninstaller. When launched
with `--uninstall`, `uninstall.rs` determines the installation scope, requests
UAC for all-users removal when necessary, stops the application, removes the
scope-appropriate shortcuts and registry entry, and schedules deletion of the
entire install directory after the uninstaller process exits.

### Offline vs online variants

- **Offline** (`--features offline`): The `app-package.zip` is embedded in the
  exe via `include_bytes!`. The exe is ~177 MB but works without internet.
- **Online** (`--features online`): The exe is ~5 MB. It downloads
  `app-package.zip` from GitHub Releases at install time using `reqwest` with
  streaming progress reporting.

### Code signing (optional)

The installer exe can be code-signed to avoid Windows SmartScreen warnings.
Signing is **opt-in** — it only activates when the relevant environment
variables are set (e.g. via GitHub Actions secrets). Without secrets, the
build produces an unsigned installer (same as before).

Two signing modes are supported:

1. **PFX certificate** (self-signed or org cert):
   - `CODE_SIGNING_CERT_BASE64` — base64-encoded PFX certificate
   - `CODE_SIGNING_CERT_PASSWORD` — PFX password
   - `CODE_SIGNING_TIMESTAMP_URL` — RFC 3161 timestamp server (default:
     `http://timestamp.digicert.com`)
   - Uses `signtool sign` (ships with Windows SDK, available after
     `vcvars64.bat`).

2. **Azure Key Vault** (preferred for EV certs / HSM-backed certs):
   - `AZURE_KEY_VAULT_URL` — Key Vault URL
   - `CODE_SIGNING_CERT_SHA1` — certificate thumbprint in Key Vault
   - `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_TENANT_ID` —
     service principal credentials
   - Uses `AzureSignTool sign` (must be installed on the build machine).

The signing step runs **after** the Tauri build completes, as an additional
command in the generated `.bat` script (`scripts/buildTauri.mjs`). The
installer exe is located at
`<CARGO_TARGET_DIR>/release/bundle/nsis/Android UI MCP Server Setup_*.exe`.

In CI (`.github/workflows/build-installers.yml`), all signing secrets are
passed as environment variables to the `npm run dist:tauri:offline` step.
GitHub Actions silently skips unset secrets (empty string), so the build
works without any signing configuration.

### App packaging (Rust binary + UI assets)

The installer embeds the Rust MCP server binary and UI assets. The offline
variant uses `include_bytes!` to embed the zip at compile time; the online
variant downloads it from GitHub Releases at install time.

The `app-package.zip` contains:
1. `Android UI MCP Server.exe` — the Tauri desktop app (native, owns MCP TCP listener)
2. `android-mcp-proxy.exe` — the stdio ↔ TCP proxy binary (spawned by AI clients)
3. `ui/dist/` — the built React frontend (served by Tauri's WebView)
4. `assets/icons/` — application icons

Output: `release/app-package.zip` (~50 MB with deflate)

## Linting (Oxlint)

The project uses [Oxlint](https://oxc.rs/) (v1.75) for linting — a
high-performance Rust linter. Oxlint is configured in `.oxlintrc.json` with
the `correctness` category at error level (blocking) and `suspicious`,
`perf`, `style` at warn level (non-blocking). Plugins: `typescript`, `oxc`,
`unicorn`, `react`, `jsx-a11y`, `import`, `promise`.

The build gate (`lint:check` in `npm run build`) runs `oxlint --quiet`,
so only **errors** block the build — warnings are visible but non-blocking.

```
npm run lint:check   # blocking gate (errors only) — part of npm run build
npm run lint:fix     # auto-fix safe lint issues
npm run lint         # lint, show all warnings + errors
```

Configuration highlights (`.oxlintrc.json`):
- `categories.correctness: "error"` — correctness rules are blocking
- `categories.suspicious/perf/style: "warn"` — non-blocking warnings
- `plugins` — typescript, oxc, unicorn, react, jsx-a11y, import, promise
- `react-hooks/exhaustive-deps: "warn"` — non-blocking (intentional suppressions)
- `typescript/no-non-null-assertion: "error"` — non-null assertions are errors
- `ignorePatterns` — excludes installer, src-tauri/gen, target, crates, dist

### CPU performance rules (React / TypeScript / Node.js)

The following rules are explicitly configured to keep the project CPU-performant.
Rules at **error** level block the build; rules at **warn** level are visible
but non-blocking (existing violations are being addressed gradually).

**Blocking (error) — zero current violations:**

*Performance group (tree-shaking / bundling / runtime):*
- `performance/noAccumulatingSpread` — spread in `.reduce()` causes O(n²); use `.push()` instead
- `performance/noBarrelFile` — barrel files force the bundler to load all modules, wasting CPU/memory at startup
- `performance/noDynamicNamespaceImportAccess` — dynamic access on `import * as` prevents tree-shaking
- `performance/noReExportAll` — `export *` prevents tree-shaking, loading unnecessary code

*Complexity group (V8 JIT / runtime overhead):*
- `complexity/useArrowFunction` — arrow functions don't create `this` binding → less runtime overhead vs function expressions

*Style group (V8 optimization):*
- `style/useShorthandAssign` — shorthand assignment operators (`+=`, `-=`) are faster than long-form

*Nursery group (V8 JIT / React / DOM / async):*
- `nursery/noComponentHookFactories` — defining components/hooks inside other functions creates a new identity each render → React re-renders everything
- `nursery/noExcessiveNestedCallbacks` — deeply nested callbacks waste CPU stack depth
- `nursery/noLoopFunc` — functions declared inside loops capture variables → CPU/memory overhead per iteration
- `nursery/useDomNodeTextContent` — `.textContent` is faster than `.innerText` (which forces layout reflow)
- `nursery/useExhaustiveSwitchCases` — exhaustive switch statements help V8 JIT optimize branch prediction
- `nursery/useArraySome` — `.some()` short-circuits on first match; verbose `filter().length > 0` iterates all elements
- `nursery/useIncludes` — `.includes()` is V8-optimized vs manual `indexOf() !== -1` or `find()` loops
- `nursery/useMathMinMax` — `Math.min()`/`Math.max()` are native; ternaries for simple comparisons are slower
- `nursery/useDisposables` — disposable objects (streams, connections) not properly disposed waste CPU/resources
- `nursery/noImpliedEval` — `eval()`-like methods (`setTimeout("string")`) prevent V8 optimization of the entire scope
- `nursery/noMisusedPromises` — Promises passed where void/sync functions are expected waste CPU on unnecessary microtasks

**Non-blocking (warn) — existing violations being addressed:**

*Performance group:*
- `performance/noAwaitInLoops` — serializes async operations, kills event loop throughput (52 violations — some intentional in ADB polling)
- `performance/noDelete` — `delete` prevents V8 hidden class optimizations, CPU deopt (4 violations)
- `performance/noJsxPropsBind` — `.bind()`/arrow functions in JSX props create new function each render → React re-render CPU waste (58 violations)
- `performance/noNamespaceImport` — `import * as` prevents tree-shaking (28 violations — common in Node.js `fs`/`path` imports)
- `performance/useTopLevelRegex` — regex compilation is CPU-expensive; literals should be hoisted to module scope (249 violations)

*Complexity group (V8 JIT hints):*
- `complexity/noForEach` — chained `forEach`+`filter`+`map` = multiple iterations; prefer `for...of` (1 violation)
- `complexity/useOptionalChain` — optional chaining (`?.`) is V8-optimized vs manual `&&` checks (16 violations)
- `complexity/noBannedTypes` — banned types (`Function`, `Object`) prevent V8 type specialization (2 violations)
- `complexity/useLiteralKeys` — computed property access with string literals is slower than dot notation (6 violations)
- `complexity/noUselessFragments` — useless `<></>` fragments create extra React elements → CPU waste in reconciliation (1 violation)
- `complexity/noUselessCatch` — empty `catch` blocks add try/catch overhead without handling (1 violation)
- `complexity/useIndexOf` — `.indexOf()` is faster than `.findIndex()` for simple value checks (1 violation)

*Suspicious group (V8 deopt / React re-render):*
- `suspicious/noLeakedRender` — leaked render values cause unnecessary React re-renders (15 violations)
- `suspicious/noGlobalIsNan` — global `isNaN()` does type coercion; `Number.isNaN()` is faster (1 violation)

*Style group (V8 optimization):*
- `style/noNonNullAssertion` — non-null assertions (`!`) prevent V8 from optimizing null checks (25 violations)
- `style/useTemplate` — template literals are better optimized by V8 than string concatenation (4 violations)
- `style/useNodejsImportProtocol` — `node:` protocol imports are faster (skips module resolution) (30 violations)

*Nursery group (async / DOM):*
- `nursery/useDomQuerySelector` — `querySelector` is faster than `getElementById`/`getElementsByClassName` (6 violations)
- `nursery/useAwaitThenable` — `await` on non-Promise values wastes a microtask (27 violations)
- `nursery/noFloatingPromises` — unhandled Promises waste CPU and can silently swallow errors (3 violations)
- `nursery/noBaseToString` — default `[object Object]` toString is CPU-wasteful and hides bugs (18 violations)

## Security (Trivy CVE scan)

The project uses [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan)
to run [Aqua Security's Trivy](https://aquasecurity.github.io/trivy/) vulnerability
scanner. `trivy-scan` is a transparent wrapper that downloads the official Trivy
binary for your OS/CPU on first use, verifies its SHA-256 checksum, caches it in
your user cache directory, and forwards all arguments to the real `trivy` binary.
No Docker, no package manager, no manual installation is required.

The scan focuses on HIGH and CRITICAL severity vulnerabilities that have a known
fix (`--ignore-unfixed` filters out CVEs with no available patch).

```
npm run trivy:scan  # scan for HIGH/CRITICAL CVEs (table output); configured via trivy.yaml
```

Use `TRIVY_SCAN_VERSION=pinned` for deterministic, offline-safe CI runs.

In CI (`.github/workflows/ci.yml`), the `test` job runs the full Wireit build
which includes `trivy:scan` as a blocking gate, and a separate
`security-reports` job generates JSON + HTML reports as artifacts (30-day
retention).

## Tests

The TypeScript test suite (Vitest) has been removed along with the TS backend.
The Rust crates (`mcp-server`, `mcp-common`) do not yet have unit tests — this
is tracked as a TODO item (H11 in `TODO.md`). The frontend (`ui/`) has no
dedicated tests yet either.

```
cargo test -p mcp-server    # run Rust unit tests (when implemented)
cargo test -p mcp-common    # run shared crate tests
```

There is no GitHub Actions e2e workflow: GitHub-hosted runners can't reliably run the
Android emulator, and there's no real device attached in CI. Real-device/emulator testing
is a local-only, developer-driven flow.

## CI

`.github/workflows/ci.yml` runs on push/PR to `main`, on both `ubuntu-latest`
and `windows-latest` (the project has Windows-specific ADB fallback code). Each
job runs:
- `npm ci && npm run build` — UI build + lint gates + Rust quality gates
  (`cargo:fmt`, `cargo:clippy`, `cargo:deny`, `cargo:machete` via wireit)
- `cargo check -p mcp-server` — Rust type check
- `cargo clippy --workspace --all-targets -- -D warnings` — Rust lints
- `cargo deny check` — dependency/license/security audit
- `cargo machete` — unused dependency detection
- `cargo test -p mcp-server` — Rust unit tests

A separate `security-reports` job runs Trivy in parallel and generates JSON/HTML
vulnerability reports (non-blocking — the blocking trivy-scan runs via wireit
in the build job).

`.github/workflows/rust-analysis.yml` runs nightly-only analysis on PR/push to
`main`:
- **Company lints** (dylint) — custom `company_lints` library on
  `nightly-2026-04-16` toolchain
- **Miri** — memory-safety / UB detection for `unsafe` code on latest nightly

Both nightly jobs use `scripts/setupRustTools.mjs` to auto-install the required
tools and toolchains.

## Rust workspace

The project uses a 100% Rust backend (the TypeScript backend has been completely
removed). The Rust workspace lives at the project root and contains three crates:

```
Cargo.toml                     # Workspace root (members, shared deps, release profile)
crates/
├── mcp-common/                # Shared crate (installer + server)
│   └── src/
│       ├── lib.rs             # Re-exports
│       ├── scope.rs           # InstallScope (CurrentUser / AllUsers)
│       ├── registry.rs        # Windows uninstall registry entries
│       ├── shortcuts.rs       # Desktop + Start Menu .lnk creation
│       ├── adb.rs             # Detect/install ADB via package manager (zip fallback)
│       ├── detect.rs          # Find/remove existing installations
│       ├── mcp_clients.rs     # Detect 11 MCP clients (Claude, Cursor, Windsurf, Devin, etc.)
│       └── privilege.rs       # UAC elevation (ShellExecuteW "runas")
└── mcp-server/                # Main MCP server crate (82 tools, domain library)
    └── src/
        ├── lib.rs             # Module declarations + re-exports
        ├── adb/               # ADB client (adb_client crate, pure Rust TCP protocol)
        ├── ui/                # UIAutomator2 bridge (XML parser, selector engine)
        ├── webview/           # Chrome DevTools Protocol client (tokio-tungstenite)
        ├── playwright/        # Playwright controller (CDP-based WebView automation)
        ├── scrcpy/            # Live Preview (H.264 streaming + touch injection)
        ├── emulator/          # AVD management (avdmanager/emulator CLI wrappers)
        ├── setup/             # MCP client config detection + apply
        ├── daemon.rs          # MCP TCP listener + authenticated discovery file
        ├── diagnostics.rs     # Event broadcasting (tokio::broadcast, change detection)
        ├── app_event.rs       # AppEvent enum (domain → adapter event type)
        ├── json_rpc.rs        # JSON-RPC 2.0 protocol handling
        └── tools/             # All 82 MCP tool implementations
            ├── registry.rs    # ToolRegistry + McpTool trait
            ├── adb/           # 22 ADB tools
            ├── ui/            # 32 UI tools
            └── pw/            # 28 Playwright/WebView tools
src-tauri/                     # Tauri desktop shell (GUI dashboard, replaces former Electron app)
├── Cargo.toml                 # Tauri deps (tauri, single-instance, shell plugin)
├── tauri.conf.json            # Window config, CSP, bundle settings
├── capabilities/default.json  # Tauri v2 permissions
├── icons/                     # App icons (copied from installer)
└── src/
    ├── main.rs                # Binary entry point (windows_subsystem = "windows")
    └── lib.rs                 # Tauri app builder + background task spawning
```

### Build

```bash
# Set CARGO_TARGET_DIR to a temp dir to avoid Windows Defender file-lock issues
$env:CARGO_TARGET_DIR = "C:/temp/android-mcp-build"

cargo check --workspace         # type-check all crates
cargo build --workspace         # build all crates
cargo build -p mcp-server       # build just the MCP server binary
cargo build -p android-ui-mcp-server-app  # build the Tauri app
```

### Key Rust crate dependencies

| Node.js dep (original) | Rust crate | Notes |
|---|---|---|
| `@modelcontextprotocol/sdk` | `rust-mcp-sdk` 0.10 (server+stdio only) | 100% MCP conformance, stdio transport |
| `@yume-chan/adb` (6 pkgs) | `adb_client` 3.2 | Pure Rust ADB protocol over TCP |
| `ws` (CDP) | `tokio-tungstenite` 0.27 | WebSocket client for CDP |
| `sharp` | `image` + `imageproc` | Template matching via `match_template_parallel` |
| `fast-xml-parser` + `xpath` | `quick-xml` | UIAutomator XML hierarchy parsing |
| `execa` | `std::process::Command` / `tokio::process::Command` | |
| `adm-zip` | `zip` (already in installer) | |
| `qrcode` | `qrcode` | |

### Architecture notes

- **MCP TCP listener**: `daemon.rs` implements an authenticated localhost TCP
  listener. The Tauri app binds an ephemeral port, writes a discovery file
  (`android-mcp-host.json` with port + token + instanceId), and accepts
  connections from `android-mcp-proxy` binaries. Each proxy authenticates
  with a constant-time token comparison before forwarding JSON-RPC.
- **JSON-RPC**: `json_rpc.rs` implements the JSON-RPC 2.0 protocol
  (`initialize`, `tools/list`, `tools/call`, notifications, error codes).
- **Tool registry**: `tools/registry.rs` defines the `McpTool` trait (async `execute`)
  and `ToolRegistry` struct. All 82 tools are registered in `register_all()`.
- **Tauri shell**: `src-tauri/src/lib.rs` owns `AppCore` (the shared state)
  and spawns the MCP TCP listener via `daemon::start_mcp_host`. The React
  frontend communicates via `invoke` (commands) + `Channel<UiEvent>` (events).
- **Diagnostics**: `diagnostics.rs` broadcasts `AppEvent` via
  `tokio::sync::broadcast` with change detection (skips redundant snapshots).
  The Tauri adapter subscribes and forwards to the frontend Channel.
- **CDP tools**: All 28 Playwright tools currently return a placeholder
  "WebView CDP connection not yet established" — they need a runtime device context
  to discover the WebView debugging port via ADB.

## Mandatory Build Verification Before Finishing

**Before declaring work done, you MUST run a build verification covering
both the application and the installer.** A Devin `Stop` hook
(`.devin/hooks.v1.json` → `.devin/scripts/verify-build.mjs`) enforces this
automatically — if any build step fails, the hook blocks the stop and forces
you to fix the issue. By default the hook runs `npm run verify:quick` (all
quality gates + tests + `cargo check` on the installer workspace, without
release builds); `VERIFY_FULL=1` makes it run the full `npm run verify`.

### Required build steps

Run the single aggregate command — it chains all gates via
Wireit (Google's incremental build tool):

```bash
# Quick verification (default stop-hook check): UI + lint + security +
# Rust quality gates + tests + cargo check on the installer workspace
# (vite build, lint:check, trivy:scan, cargo:fmt, cargo:clippy, cargo:deny,
#  cargo:machete, vitest, check:installer — no release codegen/linking)
npm run verify:quick

# Full verification: everything above + release builds
# (cargo build --release for mcp-server, tauri app, and installer)
npm run verify
```

Or run individual steps (all are Wireit-cached):

```bash
# 1. UI + lint + security scan + Rust quality gates
npm run build

# 2. Rust MCP server backend (release)
npm run build:rust

# 3. Tauri desktop app (release)
npm run build:tauri

# 4. Tauri installer (release — standalone workspace in installer/src-tauri)
npm run build:installer
```

### What each step covers

| Step | Command | Verifies |
|------|---------|----------|
| Quick verification | `npm run verify:quick` | All gates + tests + `cargo check` on installer — no release builds (default stop-hook check) |
| Full verification | `npm run verify` | All of the below, chained via Wireit (content-hash cached) |
| UI + lint + Rust quality | `npm run build` | React frontend compiles, Oxlint lint passes, Trivy security scan clean, `cargo fmt --check`, `cargo clippy -D warnings`, `cargo deny check`, `cargo machete` |
| Rust backend | `npm run build:rust` | `crates/mcp-server` compiles in release mode (all 82 tools, MCP TCP listener, scrcpy, emulator) |
| Tauri app | `npm run build:tauri` | `src-tauri` (desktop dashboard shell) compiles in release mode |
| Tauri installer | `npm run build:installer` | `installer/src-tauri` (Windows installer, standalone workspace) compiles in release mode |
| E2E tests | `npm run test:e2e` | build:rust (Wireit) + Playwright verifies REST API, dashboard rendering/Socket.IO, and MCP over TCP |

### If a build fails

1. Read the error output from the failing step.
2. Fix the root cause (not just the symptom).
3. Re-run the failing step to confirm the fix.
4. The Stop hook will re-run all steps — do not try to bypass it.

### Quick iteration during development

For faster feedback during development (before the final verification):

```bash
npm run lint:check     # lint + format check only (~1s)
npm run build:ui        # UI build only (~2s)
npm run cargo:fmt       # cargo fmt --check (~1s)
npm run cargo:clippy    # cargo clippy --workspace --all-targets -- -D warnings (~30s)
npm run cargo:deny      # cargo deny check (~5s)
npm run cargo:machete   # cargo machete (~5s)
cargo check -p mcp-server  # Rust type check (~4s, no codegen)
```

These are not a substitute for the full build verification — always run the
full set before finishing.
