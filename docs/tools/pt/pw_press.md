<!-- TODO: translate to Português -->
# pw_press

Press a keyboard key in the context of a selected element in the WebView.

## Description

Locates the element via the injected Playwright automation engine and presses the specified keyboard key. Useful for submitting forms (Enter), toggling checkboxes (Space), or triggering keyboard shortcuts.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-style selector for the target element |
| key | string | ✓ | — | Keyboard key to press (e.g. `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| timeout | number | | browser default | Playwright operation timeout in milliseconds |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Examples

```json
{ "selector": "input[type='text']", "key": "Enter" }
```

```json
{ "selector": "#search", "key": "Escape" }
```
