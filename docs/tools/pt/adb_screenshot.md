<!-- TODO: translate to Português -->
# adb_screenshot

Capture a screenshot of the connected Android device.

## Description

Captures the current screen and returns it as a base64-encoded PNG. Optionally crops to a specific region of the screen.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| outputPath | string | | Local path to save the screenshot (optional — uses a temp directory if not provided) |
| region | object | | Crop to a specific screen region in pixels |
| region.x | number | (if region) | Left edge of the region in pixels |
| region.y | number | (if region) | Top edge of the region in pixels |
| region.width | number | (if region) | Width of the region in pixels |
| region.height | number | (if region) | Height of the region in pixels |
| serial | string | | Optional device serial when multiple devices are connected |

## Notes

- Always returns a base64-encoded PNG regardless of `outputPath`.
- Use `region` for cropped screenshots, e.g. to capture only a specific UI element area.

## Examples

Full screen:
```json
{}
```

Cropped region:
```json
{
  "region": { "x": 0, "y": 0, "width": 400, "height": 200 }
}
```
