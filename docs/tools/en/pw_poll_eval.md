# pw_poll_eval

Run pw_eval repeatedly until stop condition is met or maxIterations is reached.

## Description

Repeatedly evaluates a JavaScript expression in a WebView until a stop condition is met or `maxIterations` is reached. The stop condition is a JavaScript boolean expression evaluated with a local variable `result` from the current iteration. Useful for waiting on asynchronous state changes that cannot be observed via a single eval.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| expression | string | yes | — | JavaScript expression executed in each iteration |
| stopCondition | string | yes | — | JavaScript boolean expression evaluated with local variable `result` from current iteration |
| maxIterations | number | yes | — | Maximum number of polling iterations |
| intervalMs | number | yes | — | Delay between iterations in milliseconds |
| returnAll | boolean | | false | When true, return all iteration results; otherwise only the last one |
| timeoutMs | number | | 30000 | Per-iteration RPC timeout for evaluate |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- The `stopCondition` expression has access to a local `result` variable bound to the current iteration's value
- Use `returnAll: true` to inspect the full polling history

## Examples

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
