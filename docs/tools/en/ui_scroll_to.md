# ui_scroll_to

Scroll the screen or a scrollable container to bring an element into view.

## Description

Scrolls in the specified direction until the target element is visible, or scrolls to a specific element identified by a selector. Supports native UI scrollable containers.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| xpath | string | ✓ | XPath-like selector of the element to scroll to |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
