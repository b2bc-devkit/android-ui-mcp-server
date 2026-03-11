<!-- TODO: translate to Português -->
# pw_querySelectorAll

Find all DOM elements matching a Playwright-style selector in the WebView.

## Description

Uses the injected Playwright automation engine to locate all elements that match the selector. Returns a list of elements with their properties, attributes, and bounding boxes.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-style selector (CSS, XPath, `text=`, `role=`, etc.) |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Examples

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
