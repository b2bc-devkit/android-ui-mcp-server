<!-- TODO: translate to Português -->
# pw_fill

Fill an input element with a value using a Playwright-style selector.

## Description

Locates an input/textarea element in the connected WebView via the injected Playwright automation engine, clears it, and types the specified value.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-style selector targeting the input element |
| value | string | ✓ | — | Value to fill into the input |
| timeout | number | | browser default | Playwright operation timeout in milliseconds |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds. Increase when WebView or page is slow to respond |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Clears the existing value before filling
- Use `pw_press` with `Enter` after filling to submit forms

## Examples

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
