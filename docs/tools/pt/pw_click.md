<!-- TODO: translate to Português -->
# pw_click

Click on an element in a WebView using a Playwright-style selector.

## Description

Locates the element via the injected Playwright automation engine, then clicks it. Supports all Playwright selector types including CSS, XPath, text, and role selectors.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-style selector (CSS, XPath, `text=`, `role=`, etc.) |
| timeout | number | | browser default | Playwright operation timeout in milliseconds |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds. Increase when WebView or page is slow to respond |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Use `timeout` to control how long Playwright waits for the element to be clickable
- Use `timeoutMs` to control how long to wait for the injected script to respond

## Examples

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
