<!-- TODO: translate to Português -->
# ui_findElements

Find all UI elements matching given criteria in the current view hierarchy.

## Description

Searches the UIAutomator2 UI hierarchy (or WebView DOM) for elements matching one or more criteria. Supports XPath, class name, text, resource ID, content description, package name, and clickability filters.

When `webview: true`, queries the connected WebView DOM using a CSS selector.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| xpath | string | | Raw XPath expression. Elements are `<node>` tags: `//node[@class="..."]` |
| className | string | | Android class name, e.g. `android.widget.Button` |
| text | string | | Exact text match |
| textContains | string | | Partial text match (substring) |
| resourceId | string | | Resource ID, e.g. `com.example:id/submit` |
| contentDesc | string | | Content description / accessibility label |
| packageName | string | | Package name filter, e.g. `com.example.app` |
| clickable | boolean | | Only return clickable elements |
| maxResults | number | | Max elements to return (default: 50) |
| webview | boolean | | Search in connected WebView DOM instead of native UI |
| cssSelector | string | | CSS selector for WebView mode (used when `webview: true`) |
| serial | string | | Optional device serial (native UI mode only) |

## Examples

Find all buttons:
```json
{ "className": "android.widget.Button" }
```

Find by text:
```json
{ "text": "Login" }
```

Find in WebView by CSS:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
