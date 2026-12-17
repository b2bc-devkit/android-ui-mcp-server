# adb_screenshot

Capture a screenshot of the connected Android device.

## Description

Captures the current screen and returns it as a base64-encoded PNG. Optionally crops to a specific region of the screen.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| outputPath | string |  | Optional local path to save the screenshot file |
| quality | number |  | Optional JPEG quality (1-100). If specified, the mimeType is intended to be image/jpeg (PNG is still returned for now) |
| region | object |  | Optional crop region { x, y, width, height } in device pixels |
| scale | number |  | Optional scale factor to apply to the screenshot |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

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
