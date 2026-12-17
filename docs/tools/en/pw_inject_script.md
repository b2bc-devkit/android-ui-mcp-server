# pw_inject_script

Inject and execute JavaScript in the connected WebView via Chrome DevTools Protocol.

## Description

Executes arbitrary JavaScript code in the WebView page context using CDP's `Runtime.evaluate`. Supports `await` for async operations. Unlike `pw_eval`, the script is executed directly without IIFE wrapping, giving full control over execution context.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| script | string | ✓ | JavaScript code to inject into the page |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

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
