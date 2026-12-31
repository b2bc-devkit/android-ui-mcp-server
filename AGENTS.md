# AGENTS.md

Notes for AI agents and humans working in this repository.

## Architecture

**Native Tauri application with a Rust backend. No HTTP server, no Socket.IO,
no daemon, no custom installer. The Tauri app IS the backend.**

AI clients spawn `android-mcp-proxy` (stdio), which bridges to the singleton
Tauri app over authenticated localhost TCP. The React frontend uses only
Tauri IPC (`invoke` and `Channel`).

Crates:

- `crates/mcp-server/` — domain library: MCP protocol, 83 tools, ADB, emulator,
  scrcpy, WebView/CDP, diagnostics, setup, process helpers and MCP-client detection.
- `crates/android-mcp-proxy/` — tiny stdio ↔ TCP proxy binary; no domain logic.
- `src-tauri/` — Tauri desktop app adapter: commands, tray, lifecycle, windowing.

`crates/mcp-common/` and `installer/` no longer exist. Do not reintroduce them.
The distributable artifacts are bare binaries — there is no `.app` bundle
and no installer. Everything the app needs at runtime (tray icon, docs,
README) is embedded at compile time.

**macOS Local Network privacy is load-bearing.** macOS fail-closes all LAN
traffic of any process chain whose responsible binary has no bundle
identity — the system cannot construct a consent prompt for a bare
executable, so pairing/connecting/mDNS silently die with EHOSTUNREACH
("No route to host"). The fix is not a bundle: `src-tauri/build.rs` embeds
`src-tauri/Info.plist` into the Mach-O `__TEXT,__info_plist` section at link
time, which gives the bare binary a promptable identity. The TCC grant is
keyed by `CFBundleIdentifier` and survives rebuilds and brew upgrades.
Never strip the link arg or the `CFBundle*` keys from that plist, and never
ship the macOS binary built without them — wireless pairing is impossible
without this. `android-mcp-proxy` does not need the section because it only
talks to loopback, which is exempt.

- macOS: `Android-UI-MCP-Server-<version>-macos-universal.tar.gz` with
  universal `android-ui-mcp-server` + `android-mcp-proxy` at the root
- Linux: `Android-UI-MCP-Server-<version>-linux-x64.tar.gz` with both
  binaries at the root
- Windows: `Android-UI-MCP-Server-<version>-windows-x64.zip` with both
  `.exe` files at the root

**Linux runtime links the system GTK/WebKit libraries.** The Tauri tray app
binary dynamically links `libwebkit2gtk-4.1` and `libayatana-appindicator3`
(and GTK3 transitively), which Homebrew cannot provide in a way a bare
binary would resolve — users install them with the distribution's package
manager (the formula caveats and the README spell out the Debian/Fedora
package names). CI (`ci.yml` build matrix and the `linux` job in
`release.yml`) compiles on `ubuntu-latest` with the dev packages installed;
the same dependency list must stay in sync in both workflows. The webview
is lazy, but the dynamic linker resolves these libraries at process load
time regardless — they are hard runtime requirements, not optional.

## Build and verification

```bash
npm run build          # UI + lint + security + Rust quality gates
npm run verify:quick   # gates + tests, no release builds
npm run verify         # gates + tests + release builds
npm run build:ui       # vite UI build
npm run build:rust     # mcp-server library + android-mcp-proxy release build
npm run build:tauri    # Tauri app release build
npm run dist:macos     # universal Homebrew tarball in release/
npm run dist:linux     # Linux x64 Homebrew tarball in release/
npm start              # run Tauri app in release mode
```

Mandatory before finishing: `npm run verify:quick` (the Devin Stop hook also
runs it) and fix all failures. Use `npm run verify` for release-affecting work.

## Device end-to-end coverage

`npm run test:e2e:device` (`e2e/mcp-tools.spec.ts`) exercises **every one of
the 83 MCP tools** against a real Android emulator running the project test
app. It is intentionally not part of the verify gates because it needs the
Android SDK and an emulator or device:

- The test app (`com.example.mcptestapp`) lives in `e2e/test-app/` as plain
  Java sources and is compiled by `scripts/buildTestApp.mjs` directly from
  the SDK's `aapt2`/`d8`/`apksigner` — no Gradle, content-hashed so it
  rebuilds only when inputs change. Never hand-edit the APK.
- Device selection is deterministic: a booted emulator is preferred, the
  first AVD is booted when nothing is connected, and the whole suite skips
  with an explicit reason when neither exists.
- Every test re-establishes its own app state (force-stop + launch +
  condition-based waits), so failures never cascade — a red step means that
  step. Do not reintroduce serial-mode dependency chains.
- The final test diffs the live `tools/list` catalogue against the tools the
  run actually invoked. Adding a tool without extending this spec fails the
  suite — extend the spec in the same change.

Miri is useful only for targeted pure-logic filters, with isolation disabled
because even the pairing state machine reads the realtime clock:
`MIRIFLAGS=-Zmiri-disable-isolation cargo +nightly miri test -p mcp-server --lib -- pairing:: app_event::`.
A full workspace Miri run is not currently expected to complete: large parts
of the suite intentionally exercise process spawning, sockets and filesystem
effects that Miri does not support, so the first unsupported-operation failure
is environmental rather than evidence of undefined behavior.

## Package manager releases

macOS and Linux users install the formula from `b2bc-devkit/homebrew-tap`
(a formula, not a cask — cask installs propagate quarantine xattrs that break
direct execution of unsigned binaries on macOS, which kills
`android-mcp-proxy` for MCP clients; casks do not exist on Linux at all):

```bash
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
```

Windows users install from `b2bc-devkit/scoop-bucket`:

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

All three repositories are public; installs need no authentication.

## Auto-update

The app updates itself through the installing package manager
(`src-tauri/src/update.rs`):

- **macOS+Linux/Homebrew** — the check fast-forward-pulls only the
  `b2bc-devkit/homebrew-tap` git checkout and runs `brew upgrade` in the
  background while the app is alive; the UI only asks for a restart. It must
  not use global `brew update`: Homebrew holds that lock on an inherited file
  descriptor, and a stray daemon can keep it pinned indefinitely.
  Detection covers Cellar, prefix-bin and `brew services` opt-link launch
  paths across the `/opt/homebrew`, `/usr/local` and linuxbrew
  (`/home/linuxbrew/.linuxbrew`) prefixes.
- **Windows/Scoop** — staged update, because Scoop refuses to upgrade an app
  whose processes (including `android-mcp-proxy.exe`) are alive and Windows
  locks running executables. The check only refreshes buckets and scans
  `<scoop>\buckets\*\bucket\android-ui-mcp-server.json` for a newer
  version. The restart helper is a detached PowerShell `-EncodedCommand`
  script that waits for process exit, kills lingering proxies, runs
  `scoop update`, verifies the versioned install directory, writes
  `update-result.json` next to the discovery file and relaunches through the
  stable `current` junction. A failed upgrade surfaces as an error status at
  the next startup.

## Uninstall

The update control popover exposes an Uninstall action (confirmed in the UI)
that quits the app and removes the installation through the same detached
helper architecture as the updater:

- **macOS/Homebrew** — the helper runs `brew services stop` first (launchd
  `keep_alive` would otherwise relaunch the exiting app), waits for the
  process to die, runs `brew uninstall` and removes the app data directory.
- **Windows/Scoop** — the PowerShell helper waits for exit (capped), runs
  `scoop uninstall` (`--global` when detected), then removes the app data
  directory.

MCP-client configuration entries pointing at `android-mcp-proxy` are not
edited automatically — they belong to other applications.

Local release flow:

```bash
npm run dist:macos
npm run dist:linux   # on a Linux host/VM — or download the CI-built asset
# clone b2bc-devkit/homebrew-tap next to this repo or pass --tap-dir
node scripts/publishBrew.mjs --tap-dir /path/to/homebrew-tap
```

`.github/workflows/release.yml` builds all three artifacts on `v*` tags
and publishes the tap and bucket. The macOS universal tarball intentionally
builds on `macos-15-intel`: the aarch64 slice is cross-compiled, never
executed, and Intel runners avoid the Apple-Silicon hosted-runner capacity
failure that prevented v3.3.0 from publishing the formula. CI uses the
org-owned GitHub App `b2bc-devkit-release` to update both. The app is
installed on `b2bc-devkit/homebrew-tap` and
`b2bc-devkit/scoop-bucket` with contents write access. `BREW_TAP_APP_CLIENT_ID` is a repo Actions variable and
`BREW_TAP_APP_PRIVATE_KEY` is a repo Actions secret; the workflow exchanges
them for a one-hour installation token scoped to the target repository.

## Documentation

`README.md` is the source of truth; the 11 translations (`README.<lang>.md`)
must mirror its section structure. When adding, removing or rewording a
user-facing section in the English README, update all translations in the
same change — they have fallen out of sync before (the Installation section
was missing from every translation for several releases).

Tool reference documentation under `docs/tools/` is schema-synchronized by
`npm run tool-docs` (`scripts/syncToolDocs.mjs`). The script asks the Rust
registry for live `input_schema()` definitions (via
`crates/mcp-server/examples/tool_schemas.rs`) and rewrites the marked
`TOOL_PARAMETERS` blocks in all 12 locales. Parameter structure must never be
edited manually; localized description cells may be edited and are preserved
on later runs. Hand-written JSON examples are preserved only while every
example validates against the schema — invalid sections are replaced with a
canonical generated example. Build and dist pipelines run the sync step, so
schema changes must be followed by committing the regenerated docs.

## Conventions

- One MCP tool struct per file; register centrally in `tools/registry.rs`.
- Frontend/backend communication only through Tauri native IPC.
- Keep the app tray-only at startup; create the WebView lazily.
- Do not commit secrets or signing certificates.
- Repository URLs use `b2bc-devkit/android-ui-mcp-server`.
- The UI is a borderless tonal-island system: depth comes from the surface
  tokens in `ui/src/styles/tokens.css` plus 6px canvas gutters, never from
  structural `border` rules. All icons are Lucide SVGs rendered through the
  `Codicon` compatibility wrapper (`strokeWidth` 1.5, strict 12/14/16/18px
  scale) — do not add other icon families or the codicon font back.
- Feature components compose the shared primitives in
  `ui/src/components/ui/` (`AppButton`, `IconButton`, `CollapsibleSection`,
  `ListRow`, `StatusDot`, …) instead of ad-hoc markup.
