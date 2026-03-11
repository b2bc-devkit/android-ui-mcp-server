<!-- TODO: translate to Português -->
# ui_findByImage

Find a UI element by matching a template image on the screen.

## Description

Takes a template image (either from a file path or base64-encoded) and searches for it on the current device screen using template matching. Returns the screen coordinate(s) where the template was found.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| templatePath | string | (or base64) | — | Path to template image file |
| templateBase64 | string | (or path) | — | Base64-encoded template image |
| threshold | number | | 0.8 | Match threshold (0–1). Higher = stricter matching |
| returnAll | boolean | | false | Return all matches above threshold. Default returns only the best match. |
| serial | string | | — | Optional device serial |

## Notes

- The template image should be a cropped portion of the screen at the same resolution as the device.
- Lower `threshold` values allow more lenient matching but may return false positives.

## Examples

```json
{
  "templatePath": "/path/to/button_template.png",
  "threshold": 0.9
}
```

```json
{
  "templateBase64": "<base64 string>",
  "returnAll": true,
  "threshold": 0.75
}
```
