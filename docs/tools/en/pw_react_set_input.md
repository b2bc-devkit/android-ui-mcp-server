# pw_react_set_input

Set value in React controlled input using native setter and dispatch input/change events.

## Description

Sets a value in a React controlled input using the native value setter and dispatching `input`/`change` events to trigger React state updates. This bypasses React's synthetic event system and directly updates the underlying DOM input's value, which is necessary for React controlled components that ignore programmatic `value` assignments made via standard DOM mutation.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | yes | — | CSS selector for the target input element |
| value | string | yes | — | Value to set in the input |
| events | string[] | | ["input", "change"] | Events to dispatch after setting the value |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Uses the native value setter to bypass React's controlled-input guard
- Dispatches `input` and `change` events by default to trigger React state updates
- Use `events` to customize which events are dispatched after setting the value

## Examples

```json
{ "selector": "#email", "value": "user@example.com" }
```

```json
{ "selector": "input[name='qty']", "value": "3", "events": ["input"] }
```
