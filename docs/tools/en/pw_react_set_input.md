# pw_react_set_input

Set value in React controlled input using native setter and dispatch input/change events.

## Description

Sets a value in a React controlled input using the native value setter and dispatching `input`/`change` events to trigger React state updates. This bypasses React's synthetic event system and directly updates the underlying DOM input's value, which is necessary for React controlled components that ignore programmatic `value` assignments made via standard DOM mutation.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector of the input element |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
| value | string | ✓ | Value to set |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Uses the native value setter to bypass React's controlled-input guard
- Dispatches `input` and `change` events by default to trigger React state updates
- Use `events` to customize which events are dispatched after setting the value

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "input[name='email']",
  "value": "user@example.com"
}
```
<!-- TOOL_EXAMPLES_END -->
