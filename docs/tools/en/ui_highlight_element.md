# ui_highlight_element

Visually highlight a UI element on the device screen.

## Description

Draws a colored overlay or border on a UI element identified by XPath. Useful for screenshot debugging — take a screenshot after highlighting to visually confirm which element was targeted.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| xpath | string | ✓ | XPath-like selector of the element to highlight |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
