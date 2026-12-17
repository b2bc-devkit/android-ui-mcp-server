# pw_press

Press a keyboard key in the context of a selected element in the WebView.

## Description

Locates the element via the injected Playwright automation engine and presses the specified keyboard key. Useful for submitting forms (Enter), toggling checkboxes (Space), or triggering keyboard shortcuts.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| key | string | ✓ | Key to press (e.g. 'Enter', 'Escape', 'Tab') |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "key": "Enter"
}
```
<!-- TOOL_EXAMPLES_END -->
