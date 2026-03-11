<!-- TODO: translate to Português -->
# ui_webview

Interact with WebView content using Chrome DevTools Protocol (CDP).

## Description

Provides a multi-command interface for automating web content inside Android WebViews. Supports connecting to a specific WebView by package name, executing JavaScript, querying DOM elements, navigating, taking screenshots, and reading console logs.

This tool enables automation of web content that is not accessible through standard UIAutomator, including hybrid apps, in-app browsers, React Native, Cordova, and other web-based UI frameworks.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| command | string | ✓ | — | One of: `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog` |
| packageName | string | | — | Package name for `connect`. If omitted, the first available WebView is connected automatically |
| selector | string | | — | CSS selector for `querySelector` / `click` |
| text | string | | — | Text for `type` / `findByText` |
| script | string | | — | JavaScript code for `evaluate` |
| url | string | | — | URL for `navigate` |
| lines | number | | 100 | Number of recent log lines for `getConsoleLog` |
| serial | string | | — | Optional device serial |

## Commands

| Command | Description |
|---------|-------------|
| `list` | List all available WebViews for debugging |
| `connect` | Connect to a specific WebView (by package name) |
| `disconnect` | Disconnect from current WebView |
| `querySelector` | Find element by CSS selector |
| `click` | Click element by CSS selector |
| `type` | Type text into focused element |
| `evaluate` | Execute JavaScript and return result |
| `getText` | Get all text content from the page |
| `findByText` | Find elements containing specific text |
| `screenshot` | Take screenshot of WebView content |
| `getSource` | Get full HTML source of the page |
| `navigate` | Navigate to a URL |
| `getConsoleLog` | Get captured console log entries |
| `clearConsoleLog` | Clear the console log buffer |

## Examples

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
