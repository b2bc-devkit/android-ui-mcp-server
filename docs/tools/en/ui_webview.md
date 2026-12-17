# ui_webview

Interact with WebView content using Chrome DevTools Protocol (CDP).

## Description

Provides a multi-command interface for automating web content inside Android WebViews. Supports connecting to a specific WebView by package name, executing JavaScript, querying DOM elements, navigating, taking screenshots, and reading console logs.

This tool enables automation of web content that is not accessible through standard UIAutomator, including hybrid apps, in-app browsers, React Native, Cordova, and other web-based UI frameworks.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| command | string | ✓ | WebView command to execute. Allowed values: `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog`. |
| limit | number |  | Number of recent log lines to return for getConsoleLog (default 100) |
| packageName | string |  | Package name for the connect command (optional — first available WebView is used if omitted) |
| script | string |  | JavaScript code for the evaluate command |
| selector | string |  | CSS selector for querySelector/click commands |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
| text | string |  | Text for type/findByText commands |
| url | string |  | URL for the navigate command |
<!-- TOOL_PARAMETERS_END -->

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
