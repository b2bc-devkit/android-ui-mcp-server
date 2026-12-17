# ui_ocr

Extract text from the screen using OCR (Optical Character Recognition).

## Description

Captures a screenshot and runs OCR to extract visible text from the screen or a specific region. Returns text along with bounding box coordinates for each detected text block.

Useful for reading text rendered in images, custom fonts, or dynamically drawn views where UIAutomator accessibility tree has no text attributes.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| language | string |  | `eng` | OCR language code (default: eng). Examples: eng, pol, deu, fra, spa |
| region | object |  | — | Screen region to OCR (optional — defaults to full screen) |
| returnWords | boolean |  | `false` | Include word-level bounding boxes in result (default: false) |
| serial | string |  | — | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

Full screen OCR:
```json
{}
```

Region OCR:
```json
{
  "region": { "x": 0, "y": 200, "width": 1080, "height": 300 }
}
```
