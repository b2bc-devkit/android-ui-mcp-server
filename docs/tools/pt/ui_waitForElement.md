<!-- TODO: translate to Português -->
# ui_waitForElement

Wait for a UI element to appear on the screen.

## Description

Polls until the specified element becomes visible or the timeout is reached. Works in both native UIAutomator mode and WebView DOM mode. Useful for waiting after navigation, content loading, or async state changes.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Native: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:`, or plain text. CSS selector when `webview: true` |
| timeoutMs | number | | 10000 | Maximum time to wait in milliseconds |
| webview | boolean | | false | If `true`, wait for a CSS selector in the connected WebView DOM |
| serial | string | | — | Optional device serial |

## Notes

- In WebView mode, `ui_webview connect` must be called first
- Returns element info (bounds, attributes) on success
- Returns an error if the timeout is reached without finding the element

## Examples

```json
{ "selector": "@id:loadingSpinner", "timeoutMs": 15000 }
```

```json
{ "selector": ".dashboard-content", "webview": true, "timeoutMs": 10000 }
```
