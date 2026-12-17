# ui_screenshot_element

Take a screenshot of a specific UI element.

## Description

Captures only the area of the screen occupied by the UI element identified by the given XPath selector. Returns a base64-encoded PNG of the cropped element region.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| xpath | string | ✓ | XPath-like selector of the element to crop to |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
