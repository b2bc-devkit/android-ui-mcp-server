<!-- TODO: translate to Português -->
# pw_querySelector

Find the first DOM element matching a Playwright-style selector in the WebView.

## Description

Uses the injected Playwright automation engine to locate the first element that matches the selector. Returns the element's properties, attributes, and bounding box.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-style selector (CSS, XPath, `text=`, `role=`, etc.) |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Examples

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
