# ui_screenshot_region

Capture a screenshot of a specific region of the screen.

## Description

Takes a screenshot of the full screen and crops it to the specified pixel region. Returns a base64-encoded PNG. Useful for capturing specific areas without needing a UI element selector.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| height | number | ✓ | Region height in pixels |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| width | number | ✓ | Region width in pixels |
| x | number | ✓ | Region top-left x coordinate |
| y | number | ✓ | Region top-left y coordinate |
<!-- TOOL_PARAMETERS_END -->

## Examples

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
