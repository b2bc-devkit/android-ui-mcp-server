---
name: windows-desktop-testing
description: Verify Windows tray-only startup, lazy WebView lifecycle, and CDP regression.
---

# Windows desktop testing

## Devin Secrets Needed
None for local tray/UI tests. Android device or emulator access is required for actual streaming, not for the preview empty state.

## Prerequisites
- Follow the Windows environment blueprint, including WebView2 Runtime.
- In Git Bash use `npm.cmd`, not `npm`.
- If Windows npm/npx shims still fail, invoke their JavaScript entry points with Node:
  `node C:/hostedtoolcache/node/20.19.0/x64/node_modules/npm/bin/npm-cli.js run <script>`
  (adjust the installed Node version/path), or `node node_modules/@playwright/test/cli.js`.
- Release executable: `target/release/android-ui-mcp-server.exe`.
- Close stale app processes before a clean startup test. Do not kill unrelated WebView2 users; record baseline processes instead.
- Normal lifecycle testing must launch without `ANDROID_MCP_E2E_CDP_PORT`; CDP tests intentionally create the WebView eagerly.

## GUI lifecycle
- Windows may place the app icon in notification-area overflow: click the taskbar caret.
- Capture native-window and WebView2-process baselines before any tray click. The icon may initially appear directly in the notification area, then move to overflow; re-inspect coordinates. Stale icons from terminated test processes can disappear on hover.
- Left-click app icon opens the window; right-click exposes Show, Hide, Restart MCP and Quit.
- Maximize via native title-bar controls.
- About, Diagnostics and Live Preview are collapsible dashboard cards, not navigation tabs.
- No SDK/ADB produces expected missing-ADB and missing-avdmanager warnings.
- Verify formatted About markdown, rendered Diagnostics terminal and Live Preview empty state.
- Use Diagnostics Pin (in-memory state) and expanded About as restoration markers. Auto Scroll may change as terminal output arrives, making it a less reliable lifecycle marker.
- Capture PID and native main window handle while visible. Close via native X, then confirm that same handle still exists but is invisible. Show should restore it.
- Launch a second instance while the first is hidden: second process should exit and foreground the first window.
- Quit from the tray must terminate the app and remove `%LOCALAPPDATA%\AndroidMCPServer\android-mcp-host.json`.
- Discovery JSON includes an authentication token: inspect only PID/port/existence in evidence; do not publish raw JSON.
- A single-instance helper window can exist before the main WebView. Do not interpret `MainWindowHandle != 0` alone as a WebView: check title, visibility and WebView2 processes.

## CDP regression
`npm.cmd run test:e2e` can return Wireit "Already fresh" without running tests. For a fresh runtime test against an already-built executable, use `npm.cmd exec -- playwright test`. Distinguish actual execution from cached results.

- The CDP flag eagerly creates a **hidden** main window. Verify the native handle and CDP page before Show; use tray Show and maximize before visual assertions.
- Capture console errors/page errors starting before reload. Diagnostics can show Tauri's standard missing callback-ID warning when a page reload interrupts outstanding Channel callbacks; this is expected/preexisting for the reload test, not by itself a regression. Distinguish these warnings from console errors and native SDK/ADB failures.

## SDK-free emulator cache timing
- Launch with `RUST_LOG=info`, redirect logs, and observe at least 65 seconds without clicking emulator Refresh.
- Extract `list_avds() called` timestamps. Check startup count separately from the recurring interval; a startup burst must not be mistaken for a sustained 2-second retry loop.
- Expected missing-SDK UI text can be `avdmanager not found. Set ANDROID_HOME.` in the Emulators tool pane; this does not prove real emulator boot or device-change handling.
