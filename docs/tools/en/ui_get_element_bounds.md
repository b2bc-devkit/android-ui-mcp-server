# ui_get_element_bounds

Get the bounding box and center coordinates of a UI element.

## Description

Searches the UI hierarchy for an element matching the given criteria and returns its screen bounds (`left`, `top`, `right`, `bottom`) and center coordinates (`centerX`, `centerY`).

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| xpath | string | ✓ | XPath-like selector of the element |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
