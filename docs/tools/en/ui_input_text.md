# ui_input_text

Type text into the currently focused or selected input field.

## Description

Sends text input to the device. Can target a specific element by selector, or type into the currently focused field if no selector is given.

Supports native Android input and WebView DOM input. In WebView mode, sets the value attribute and dispatches input/change events.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| text | string | ✓ | Text to type into the focused field |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
