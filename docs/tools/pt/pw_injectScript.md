<!-- TODO: translate to Português -->
# pw_injectScript

Inject and execute JavaScript in the connected WebView via Chrome DevTools Protocol.

## Description

Executes arbitrary JavaScript code in the WebView page context using CDP's `Runtime.evaluate`. Supports `await` for async operations. Unlike `pw_eval`, the script is executed directly without IIFE wrapping, giving full control over execution context.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| script | string | ✓ | — | JavaScript code to execute. May use `await` |
| packageName | string | | — | Optional package name for explicit WebView selection when multiple WebViews are present |

## Notes

- Script runs in the WebView's page context with access to `window`, `document`, etc.
- Supports `await` at the top level (CDP handles async evaluation)
- Return value is serialized and returned as the result

## Examples

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
