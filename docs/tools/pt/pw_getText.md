<!-- TODO: translate to Português -->
# pw_getText

Get the text content of an element in the WebView.

## Description

Locates the element via the injected Playwright automation engine and returns its full text content (`element.textContent`), trimmed of leading/trailing whitespace.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-style selector |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Examples

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
