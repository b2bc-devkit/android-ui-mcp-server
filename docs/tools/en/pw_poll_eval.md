# pw_poll_eval

Run pw_eval repeatedly until stop condition is met or maxIterations is reached.

## Description

Repeatedly evaluates a JavaScript expression in a WebView until a stop condition is met or `maxIterations` is reached. The stop condition is a JavaScript boolean expression evaluated with a local variable `result` from the current iteration. Useful for waiting on asynchronous state changes that cannot be observed via a single eval.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | JavaScript expression to poll |
| intervalMs | number |  | `500` | Polling interval in milliseconds (default 500) |
| serial | string |  | — | Device serial number (optional — uses default device if omitted) |
| timeoutMs | number |  | `5000` | Maximum time to wait in milliseconds (default 5000) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- The `stopCondition` expression has access to a local `result` variable bound to the current iteration's value
- Use `returnAll: true` to inspect the full polling history

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "expression": "document.readyState"
}
```
<!-- TOOL_EXAMPLES_END -->
