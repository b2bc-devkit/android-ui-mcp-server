# ui_set_clipboard

Set the Android clipboard content to a given text value.

## Description

Writes the given text to the device clipboard. The text can then be pasted by the user or by automation using Ctrl+V / `ui_press_key paste`.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| text | string | ✓ | Text to set as the clipboard content |
<!-- TOOL_PARAMETERS_END -->

## Examples

```json
{ "text": "Hello from clipboard!" }
```
