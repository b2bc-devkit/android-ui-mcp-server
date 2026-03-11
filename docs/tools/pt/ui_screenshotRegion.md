<!-- TODO: translate to Português -->
# ui_screenshotRegion

Capture a screenshot of a specific region of the screen.

## Description

Takes a screenshot of the full screen and crops it to the specified pixel region. Returns a base64-encoded PNG. Useful for capturing specific areas without needing a UI element selector.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| x | number | ✓ | Left edge of the region in pixels |
| y | number | ✓ | Top edge of the region in pixels |
| width | number | ✓ | Width of the region in pixels |
| height | number | ✓ | Height of the region in pixels |
| serial | string | | Optional device serial |

## Examples

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
