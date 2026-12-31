# Changelog

All notable changes to the Android UI MCP Server are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [3.3.6] — 2026-12-31

### Added
- **Manual update check next to Uninstall.** The updater details popover now
  has a `Check now` action, so users do not have to infer that the version
  button is the retry/check affordance.
- **Localized uninstall confirmation.** Uninstall now opens a real modal in
  the active UI language before the package-manager removal helper starts.

### Changed
- **Simpler platform tray icons.** Windows uses a dedicated simplified
  colored two-row tray asset instead of scaling the full application icon;
  macOS uses the matching simplified monochrome template artwork.

### Fixed
- **Markdown synchronization markers no longer render as text.** HTML comment
  markers used by the README language navigation and generated tool-parameter
  tables are stripped from the rendered Markdown AST while comment-like text
  inside code samples stays intact.

## [3.3.5] — 2026-12-31

### Fixed
- **Console capture covers everything after `ui_webview connect`.** Capture
  is a page-side monkey-patch that was only installed lazily by the first
  payload-backed command, so anything logged before it — including output of
  a bare `pw_eval` — was silently dropped. The payload is now injected
  eagerly when the CDP session is established.
- **Clipboard writes no longer report fake success.** When the UiAutomator2
  server was not running yet, `ui_set_clipboard` degraded to a legacy
  broadcast that no modern device receives — reporting success while doing
  nothing. The write now starts the server on demand and fails honestly when
  it cannot come up; the dead broadcast path is removed.
- **WebView/Playwright query results arrive structured, with correct counts.**
  Payload helpers serialise their findings through `JSON.stringify` because
  CDP only transports primitives reliably — but the controller returned that
  string verbatim, so every consumer received double-encoded JSON and the
  derived element counts in `pw_query_selector_all`/`pw_get_console_log`
  always read zero. Responses are now parsed back into real arrays/objects
  before leaving the controller.
- **UI hierarchy dumps survive transient uiautomator flakes.** `uiautomator
  dump` intermittently fails or emits empty output during activity
  transitions; the bridge now retries with a short backoff before surfacing
  an error.

### Added
- **Deterministic device e2e suite covering every MCP tool.**
  `npm run test:e2e:device` drives all 83 tools against a real emulator
  running the project test app — a minimal Java application in
  `e2e/test-app/` compiled from sources by `scripts/buildTestApp.mjs`
  directly with the SDK's `aapt2`/`d8`/`apksigner` (no Gradle, content-hash
  cached). The suite self-enforces coverage: the final test diffs the live
  `tools/list` catalogue against the tools the run actually invoked, so
  shipping a tool without exercising it fails the suite.

## [3.3.4] — 2026-12-31

### Fixed
- **WebView commands no longer freeze the MCP server.** The DevTools HTTP
  client read responses with `read_to_end`, but the WebView debugger keeps
  the connection open after answering — every `connect` waited for an EOF
  that never arrived. Responses are now framed by `Content-Length`/chunked
  encoding, the WebSocket handshake and every CDP command have timeouts, and
  failed connects clean up their `adb forward` tunnels.
- **MCP tool calls now execute concurrently.** The JSON-RPC loop processed
  requests strictly one at a time, so a single slow WebView command blocked
  even trivial calls such as `adb_devices` — and one wedged command froze
  the whole AI session permanently. Calls are dispatched in parallel with
  responses matched by request id, writes serialized, and cancellation
  closing out in-flight invocations instead of leaking active rows.
- **`pw_wait_for_*` no longer starve other WebView commands.** Wait and poll
  tools held the session mutex for their entire polling loop, so the click
  or evaluation that was supposed to satisfy the wait could not run until
  the wait timed out. The controller is now a cheap cloneable handle over
  the CDP connection actor (which multiplexes commands by message id), and
  wait tools release the session lock immediately after cloning it.
- **React DevTools-style queries find React 18 roots.** Fiber detection only
  matched `__reactFiber`/`__reactInternalInstance` keys, but `createRoot`
  containers carry `__reactContainer` — so `pw_get_react_tree` and
  `pw_dump_react_tree` returned vacuous `null` trees on modern apps. The
  lookup now recognizes container keys and descends into the subtree when
  the anchor element itself is above the React root.
- **WebView connect validates renderer liveness.** Connecting to a suspended
  or destroyed renderer (background WebView) installed a dead session in
  which every command timed out; the `Runtime.enable` handshake now acts as
  a liveness probe and fails the connect with an actionable error.
- **`adb_hot_reload` actually hot-reloads.** The previous implementation
  only broadcast an intent nothing listens to. It now verifies the package
  is installed, pushes the rebuilt APK, reinstalls it with `pm install -r`
  (preserving app data), restarts the app and reports per-stage outcomes.
  The `apkPath` is cached per package for the server session, so repeat
  reloads can omit it as documented.
- **Clipboard works on Android 10+.** `ui_set_clipboard` broadcasts to a
  receiver that does not exist; it now uses the running UiAutomator2 server.
  `ui_get_clipboard` implements the Appium Settings IME flow (installing
  `io.appium.settings` when missing, explicit `ClipboardReceiver` broadcast,
  base64 payload decode, original IME restored).
- **`ui_ocr` reads real screen content.** OCR preferred the raw framebuffer
  path that yields black images on emulators; it now captures through the
  same working screencap path as screenshots.
- **`adb_screenshot` honors `region`, `scale` and `quality`.** The
  parameters were accepted and silently ignored; captures are now cropped,
  scaled and JPEG-encoded as requested, with the applied transformations
  reported in the response.
- **`ui_click_by_text` matches content descriptions.** Elements whose label
  lives in `content-desc` rather than `text` (icon buttons, accessibility
  labels) are now found and clicked.
- **`ui_webview getText` works without a selector.** It is documented as
  extracting all page text but required one; it now defaults to `body`.
- **`ui_webview screenshot` captures real images.** The command evaluated a
  placeholder script pointing at a `pw_screenshot` tool that does not exist;
  it now uses CDP `Page.captureScreenshot` and returns base64 PNG data.
- **`ui_webview findByText` no longer breaks on any input.** The generated
  XPath expression embedded the search text without escaping, producing a
  JavaScript syntax error for every query; the expression is now built with
  proper string concatenation.
- **WebView commands survive page navigation.** The payload-injection cache
  stayed true after navigation destroyed the page's JS context, leaving
  console capture and every payload-backed command broken until reconnect.
  The payload now re-evaluates on each command — the in-page guard makes
  that cheap and preserves collected state.
- **`adb_hot_reload` also caches the package name.** Both `package` and
  `apkPath` can be omitted on repeat calls within the server session, as
  the documentation always promised.

## [3.3.3] — 2026-12-30



### Changed
- **Replaced the application icon with the new Android/server artwork.** All
  size-specific PNG, Windows ICO and macOS ICNS assets, the Tauri window and
  executable icons, the WebView favicon, MCP configuration examples and npm
  package metadata now derive from `assets/icon.png`. The macOS tray template
  is regenerated as a monochrome alpha mask, and the transparent artwork is
  cropped tightly enough to remain legible at 16×16 and 32×32 tray sizes.
- **Added the product logo to every localized README.** `assets/logo.jpeg`
  now appears directly after the language switcher in all twelve README
  translations and is included in the npm package so the relative image keeps
  working outside the repository checkout.

### Fixed
- **Patched the zbus message-parsing vulnerabilities RUSTSEC-2026-0740 and
  RUSTSEC-2026-0741.** The Cargo lockfile now uses the fixed `zbus` 5.19.2
  and 6.11.1 releases required by the Tauri notification and single-instance
  plugins, with `zvariant` updated to 5.15.2.

## [3.3.2] — 2026-12-29

### Fixed
- **Opening another AI chat on Windows no longer opens the dashboard.**
  `android-mcp-proxy` now marks the host processes it launches, and the
  single-instance handler treats those activations as background service
  starts rather than user double-clicks. Concurrent MCP client startups can
  race while the first host is still binding its listener; those duplicate
  activations no longer create or focus the main window before exiting. The
  first host still starts tray-only and shows the "running in system tray"
  notification, while a deliberate second launch from the Start Menu continues
  to open the dashboard.
- **Patched the Linux D-Bus denial-of-service vulnerability
  RUSTSEC-2026-0724.** The Cargo lockfile now uses the fixed `zbus` 5.19.1
  and 6.9.0 releases required by the Tauri notification and single-instance
  plugins, and replaces the yanked `field-offset` 0.3.6 transitive release
  with 0.3.8.

## [3.3.1] — 2026-12-26

### Fixed
- **MCP clients no longer flash a console window on Windows.**
  `android-mcp-proxy.exe` is now linked as a Windows GUI-subsystem binary
  while continuing to use its inherited stdin/stdout pipes, so neither direct
  launches nor regenerated Scoop shims allocate a black console when an AI
  client starts the server. The proxy's host handoff is also explicitly
  windowless.
- **Homebrew auto-updates no longer depend on global `brew update`.** The
  updater fast-forward-pulls only the `b2bc-devkit/homebrew-tap` checkout
  before running `brew upgrade`, avoiding Homebrew's global update lock,
  which can remain pinned by an inherited file descriptor and otherwise block
  every automatic upgrade with "another brew update process is already
  running". Brief git lock contention is retried with a bounded backoff.
- **macOS release publishing no longer depends on the congested Apple Silicon
  runner pool.** The universal macOS artifact still contains both Intel and
  Apple Silicon slices; it is now cross-built on the separate Intel runner
  pool, avoiding the runner-acquisition failure that prevented the 3.3.0
  Homebrew formula from being published.

## [3.3.0] — 2026-12-23

### Changed
- **Edge strip buttons toggle individual tool islands.** Clicking the active
  square rail button now hides only that tool island instead of collapsing
  the entire left or right column; sibling islands stay visible and each
  island can be reopened independently. Whole-column collapse remains
  available by dragging the column separator to zero or through the pane
  commands.
- **Rail-to-island spacing matches the canvas gutters.** Square edge-strip
  buttons use their intended 34px hit target again and sit exactly one 6px
  gutter away from the neighboring tool island, matching the spacing between
  islands.

### Fixed
- **Icon buttons remain borderless on hover.** The shared icon-button override
  now wins over Ant Design's hover border shorthand, keeping the tonal-island
  chrome free of layout-affecting borders.
- **Scoop update checks no longer flash a PowerShell window on Windows.**
  The GUI app now starts its background update-check command with
  `CREATE_NO_WINDOW`, so starting the server from an AI chat no longer opens
  a visible console.

## [3.2.17] — 2026-12-20

### Changed
- **Session Kill now always means no automatic reconnect.** The duplicate
  "Kill (no reconnect)" menu action is gone. Kill marks the session as
  manually disconnected before dropping it, so wireless self-healing will
  not rediscover the device until the user reconnects it deliberately;
  Disconnect remains the temporary action that does not suppress
  rediscovery. The old IPC operation name remains accepted as a
  compatibility alias.

## [3.2.16] — 2026-12-20

### Added
- **Schema-driven tool reference generation.** `npm run tool-docs` exports the
  live tool definitions from the Rust registry and rewrites the marked
  parameter tables in all twelve localized documentation trees. The normal
  build and all three release-artifact scripts run the synchronization before
  embedding the docs, so parameter names, types, required flags, defaults and
  enum values can no longer drift from `input_schema()`.

### Fixed
- **Wireless ADB sessions heal themselves after Wi-Fi roaming.** Android
  wireless debugging restarts its TLS listener on a fresh random port when the
  phone changes networks, previously leaving the host transport offline until
  it was reconnected by hand. The app now correlates trusted explicit and
  mDNS transports with the phone's stable wireless-debugging identity, probes
  freshly advertised endpoints before use, drops dead transports and
  reconnects with bounded backoff. Recovery is limited to devices the host
  has already trusted; a manually disconnected device stays disconnected
  until the user deliberately reconnects that physical host.
- **Tool parameter documentation now matches the real MCP schemas.** The
  generated tables removed 180 rows for long-deleted arguments and added 79
  missing rows across the English reference set, while preserving existing
  localized descriptions for parameters that kept their meaning. Hand-written
  JSON examples are retained only when every example validates against the
  live schema; stale examples are replaced with a canonical schema-valid
  invocation. Regression coverage now compares every embedded English table
  with the registered schema in both directions and rejects any English
  example that uses unknown or omits required parameters.

## [3.2.15] — 2026-12-17

### Added
- **`diag_logs` MCP tool — the server reads itself.** A new Diagnostics
  tool category (`diag_*`, distinct from the device-facing `adb_*` log
  tools) exposes the server's own internal log stream — the same lines the
  admin UI renders in the Diagnostics panel. AI agents can now troubleshoot
  pairing, discovery, adb-server health and tool dispatch directly, with
  minimum-severity, component-tag and substring filters plus a component
  discovery field. Tool documentation ships in all twelve locales.
- **Linux installation through Homebrew.** The release pipeline now builds
  `Android-UI-MCP-Server-<version>-linux-x64.tar.gz` on Ubuntu, the tap
  formula carries macOS and Linux binaries side by side (`on_macos` /
  `on_linux` blocks), and the README documents the install for Linux users.
  Auto-update and uninstall through `brew` work on Linux exactly as on
  macOS — detection covers the linuxbrew `/home/linuxbrew/.linuxbrew`
  prefix, and the restart/uninstall helpers drive systemd-user services.
- **Skip-pairing path in the connect wizard.** The WiFi pairing-method step
  offers "Skip (already paired)" next to QR and manual pairing, taking
  previously paired devices straight to the IP:PORT connect form with full
  connect verification and inline retryable errors.

### Changed
- **Quick Connect merged into the setup wizard.** The standalone Quick WiFi
  reconnect section is gone; its functionality lives on in the wizard's
  skip-pairing path, now backed by the orchestrated connect flow (online
  verification, structured failure reporting) instead of a fire-and-forget
  `adb connect`.
- **The connect wizard no longer locks when devices are connected.** Any
  number of physical devices can be chained through it — pairing or
  connecting a new device never disturbed existing sessions, so the
  read-only overlay, the auto-collapse-on-lock behavior and the lock copy
  were removed entirely.
- **Header and panel chrome cleanup.** The redundant left/right panel
  toggle buttons are gone (the edge-strip icons already collapse/expand
  panels), the accent active-indicator bars on strip buttons are gone (the
  tonal active fill is sufficient), and the settings icon is a proper gear.
- **Stream settings no longer auto-open.** First streaming starts show a
  one-time tooltip hint on the settings gear (persistently dismissed once
  seen) instead of popping the settings panel open unprompted.
- **Professional iconography.** Debug-level and component filters use Lucide
  glyphs instead of letter chips, log rows carry the same component icons as
  the filter dropdown, and language selection renders flat SVG flag assets
  instead of emoji (which Windows renders as plain letter pairs).

### Fixed
- **Tool documentation actually renders in the UI again.** Fifty-one tool
  docs per locale still carried pre-rename camelCase file names
  (`adb_broadcastIntent.md`) while the embedded lookup keys on the exact
  snake_case tool name, so the Tools panel found no Markdown for most tools
  and silently rendered nothing. All 612 files now match their registered
  tool names, stale camelCase cross-references inside the docs were
  corrected, and a regression test walks the registry asserting every tool
  has an embedded doc.

## [3.2.14] — 2026-12-17

### Changed
- **Internal cleanup after the tonal-islands redesign.** Removed seventeen
  unused design tokens, three dead CSS rules, five orphaned UI string keys
  across all twelve locales, the obsolete all-in-one setup script superseded
  by `setup:rust-tools`, and the pre-redesign UI sketch assets. No user-facing
  behavior change.

### Fixed
- **Documentation accuracy.** `ARCHITECTURE.md` references the actual
  `useUiEvents` hook instead of the long-renamed `useSocket`, and all twelve
  README translations point the `McpTool` trait at its real home in
  `tools/registry.rs` with the corrected UI string key count.

## [3.2.13] — 2026-12-16

### Changed
- **Borderless tonal-islands refinement of the admin UI.** Structural panel,
  titlebar, status-bar, tab, input and card hairlines were removed in favor of
  a six-step cool-graphite tonal ladder, concentric 10/8/6px radii and stable
  6px canvas gutters. Floating resize handles now appear only on hover or
  while dragging.
- **Unified Lucide SVG icon system.** The mixed icon font and ad-hoc glyphs
  were replaced by one stroke-based icon family with a consistent 1.5px
  round-capped stroke and a strict 12/14/16/18px sizing ramp in fixed hit
  targets.
- **Premium compact controls and floating layers.** Buttons, inputs, selects,
  switches, cards, dropdowns, popovers, notifications and the Live Preview
  floating dock now share borderless tonal fills or the common translucent
  glass treatment with `blur(16px)` and soft depth shadows. Diagnostics level
  and component filters use custom checkmark rows with colored level badges,
  and setup integrations use selectable tonal cards instead of native checkbox
  rows.
- **Collapsed tool windows now shrink their resizable panels to 36px rounded
  header strips.** Collapsing a section yields the remaining pane space to its
  sibling instead of leaving a large empty canvas hole; expanding the section
  restores the previous split.

## [3.2.12] — 2026-12-16

### Fixed
- **Collapsed tool windows now minimize to the bottom edge of their pane.**
  Collapsing a docked section no longer merely hides its body while leaving
  the header pinned to the top; the header is anchored to the bottom of both
  tabbed side panels and center panes, matching the intended minimized
  tool-window behavior.

## [3.2.11] — 2026-12-16

### Fixed
- **Wireless live preview with Bonjour conflict-renamed devices.** ADB serial
  validation now treats serials as opaque protocol identifiers instead of a
  narrow ASCII whitelist, so `_adb-tls-connect` serials containing spaces,
  parentheses, punctuation or non-ASCII text (for example
  `adb-… (2)._adb-tls-connect._tcp`) can configure, start and stop live
  previews. Empty serials and control characters remain rejected.

## [3.2.10] — 2026-12-16

### Fixed
- **Wireless discovery with `mdns-sd` 0.23** now unescapes mDNS instance
  labels correctly, so device names containing dots or backslashes are not
  truncated and their removal events clear the discovery cache.

### Changed
- **Routine dependency refresh across the Rust and npm stacks.** Updated the
  stable Rust toolchain to 1.100.1, the Cargo lockfiles, Tauri 2.13.x,
  `adb_client` 4.0, `mdns-sd` 0.23, `flume` 0.12, `qrcode` 0.15, Dylint 6.6
  (with its pinned compiler moved to `nightly-2026-10-15`), Playwright 1.66,
  Ant Design 6.7.4, Vite 8.4.4, oxlint 1.98 and the remaining npm
  dependencies.
- **ADB protocol compatibility was updated for `adb_client` 4.** Device
  operations now use the crate's per-operation server connections, explicit
  port forwards report the endpoint returned by the ADB server, and the test
  fake implements the current SYNC response framing.
- **Removed the unused `archiver` npm package** and updated transitive
  `brace-expansion` / `cross-spawn` copies, leaving `npm audit` with zero
  known vulnerabilities.

## [3.2.9] — 2026-12-16

### Fixed
- **On-demand MCP host startup, fixing Windows MCP clients after a Scoop
  install.** `android-mcp-proxy` now launches the companion
  `android-ui-mcp-server` tray host when no usable host discovery or connection
  exists and waits up to ten seconds for a fresh authenticated endpoint. MCP
  clients therefore no longer report a server error merely because the tray
  app was not started manually. The host is spawned with null standard streams
  so it cannot capture or keep open the MCP client's stdio pipes; repeated
  launches remain harmless through the Tauri single-instance lock.

### Changed
- **Windows installation documentation and Scoop notes** now describe the
  automatic tray-host startup in all 12 README languages.

## [3.2.8] — 2026-12-16

### Changed
- **Complete visual redesign of the admin UI.** The window now follows the
  layered dark-surface language of high-end developer tools (Linear, Cursor,
  Zed): separated canvas/sidebar/surface elevations with hairline dividers
  instead of bordered boxes, Inter for UI text and JetBrains Mono with
  tabular numerals for ports, IDs, timestamps and counters, borderless
  tinted pills in place of outlined badges, and a restrained 90/10 color
  discipline where color marks only live status, errors and the primary
  action. The light theme was rebalanced to match.
- **Unified titlebar.** The header is now a single 40px strip: a centered
  command-palette trigger (Ctrl+K / Cmd+K) opens a fuzzy command overlay
  (theme toggle, log copy/clear, MCP restart/stop, update check, pane
  toggles, layout reset, per-device preview start), the MCP server state
  collapsed into a compact status pill with a popover (endpoint copy,
  restart, stop), and language/theme moved into a settings popover. On
  Windows the native titlebar is replaced by in-window min/max/close
  chrome with drag regions; on macOS the traffic lights overlay the strip.
- **Bottom status bar.** A slim 24px strip now carries the global telemetry
  that used to crowd the panel headers: ADB/UiAutomator/scrcpy widgets with
  detail popovers on the left, IPC state, human-readable uptime
  (`2d 5h` instead of raw seconds) and the app version with the updater
  control on the right. The version label is now shown even for
  installations without a package manager.
- **Live Preview.** Device tabs show only the status dot, serial and close
  button; the stage sits on a subtle dot grid with the mirrored screen
  framed in rounded corners, hairline outline and a soft shadow; the
  hardware buttons became a single centered floating icon dock (navigation,
  hardware, actions) with screen on/off and stream start/stop in an
  overflow menu; a passive HUD overlay shows the stream resolution and
  touch readiness; the static usage hint is gone. Dock buttons carry
  Ctrl+Shift/Cmd+Shift keyboard shortcuts shown in their tooltips. Empty
  states are centered with a quiet icon. Touch coordinate mapping now
  measures the canvas element directly, so clicks stay accurate however
  the stage letterboxes the video, and the floating overlays anchor to the
  stage correctly (previously they positioned against a higher ancestor).
- **Diagnostics.** The header collapsed from four rows of metadata and
  buttons to two (title + actions, then a filter row with a text filter
  and compact level/component dropdowns). The xterm.js console was
  replaced by a purpose-built DOM log stream with 24-hour timestamps,
  fixed-width colored level badges, tinted component tags and smart
  word-wrapping with hanging indents — IP addresses and durations no
  longer tear in half. The setup/uptime strip now appears only while an
  operation is actually in progress; in steady state that telemetry lives
  in the bottom status bar.
- **Connected Devices and AI Agents.** Session rows no longer repeat the
  same status five times: one status dot, the device name, a mono
  endpoint line and a discreet preview action plus a kebab menu; the row
  feeding the live preview is highlighted. Agent rows lead with the unique
  agent id, mute idle state to gray and replace the row of destructive
  Disconnect buttons with a discreet icon that only turns red on hover.
  The Emulators panel drops its permanent description paragraph.
- **Preferences persistence.** Theme and language choices now persist in
  localStorage instead of resetting to OS detection on every launch.

### Removed
- **xterm.js dependency.** The diagnostics console no longer uses
  `@xterm/xterm` / `@xterm/addon-fit`; the DOM log stream renders the
  same data with correct word wrapping and lower overhead.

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
