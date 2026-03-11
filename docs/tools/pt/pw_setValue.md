<!-- TODO: translate to Português -->
# pw_setValue

Set the value of an input element in the WebView using a Playwright-style selector.

## Description

Directly sets the `.value` property of an input element via the injected Playwright automation engine and dispatches appropriate events (`input`, `change`). Unlike `pw_fill`, this is lower-level and may bypass some framework-level event handlers.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-style selector |
| value | string | ✓ | — | Value to set on the input element |
| timeout | number | | browser default | Playwright operation timeout in milliseconds |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Prefer `pw_fill` for React/Angular/Vue inputs to properly trigger framework change detection
- Use `pw_setValue` when direct property assignment is required

## Examples

```json
{ "selector": "input#quantity", "value": "5" }
```
