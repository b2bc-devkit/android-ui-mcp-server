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
- Release executable: `target/release/android-ui-mcp-server.exe`.
- Close stale app processes before a clean startup test. Do not kill unrelated WebView2 users; record baseline processes instead.
- Normal lifecycle testing must launch without `ANDROID_MCP_E2E_CDP_PORT`; CDP tests intentionally create the WebView eagerly.

## GUI lifecycle
- Windows may place the app icon in notification-area overflow: click the taskbar caret.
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
