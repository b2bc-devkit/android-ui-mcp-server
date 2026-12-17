# ui_find_by_image

Find a UI element by matching a template image on the screen.

## Description

Takes a template image (either from a file path or base64-encoded) and searches for it on the current device screen using template matching. Returns the screen coordinate(s) where the template was found.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| templateBase64 | string | ✓ | Base64-encoded PNG template image to search for |
| threshold | number |  | Match confidence threshold 0..1 (default 0.8) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- The template image should be a cropped portion of the screen at the same resolution as the device.
- Lower `threshold` values allow more lenient matching but may return false positives.

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "templateBase64": "<base64-encoded-image>"
}
```
<!-- TOOL_EXAMPLES_END -->
