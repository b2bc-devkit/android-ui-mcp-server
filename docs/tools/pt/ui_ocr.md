<!-- TODO: translate to Português -->
# ui_ocr

Extract text from the screen using OCR (Optical Character Recognition).

## Description

Captures a screenshot and runs OCR to extract visible text from the screen or a specific region. Returns text along with bounding box coordinates for each detected text block.

Useful for reading text rendered in images, custom fonts, or dynamically drawn views where UIAutomator accessibility tree has no text attributes.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| region | object | | Crop to a specific screen region before OCR |
| region.x | number | | Left edge in pixels |
| region.y | number | | Top edge in pixels |
| region.width | number | | Width in pixels |
| region.height | number | | Height in pixels |
| serial | string | | Optional device serial |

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
