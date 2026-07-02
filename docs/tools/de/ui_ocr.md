# ui_ocr

Text vom Bildschirm mit OCR (Optical Character Recognition) extrahieren.

## Beschreibung

Nimmt einen Screenshot auf und führt OCR aus, um sichtbaren Text vom Bildschirm oder einem bestimmten Bereich zu extrahieren. Gibt Text zusammen mit Bounding-Box-Koordinaten für jeden erkannten Textblock zurück.

Nützlich zum Lesen von Text, der in Bildern, benutzerdefinierten Schriftarten oder dynamisch gezeichneten Ansichten gerendert wird, bei denen der UIAutomator-Accessibility-Baum keine Textattribute hat.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| region | object | | Vor der OCR auf einen bestimmten Bildschirmbereich zuschneiden |
| region.x | number | | Linker Rand in Pixeln |
| region.y | number | | Oberer Rand in Pixeln |
| region.width | number | | Breite in Pixeln |
| region.height | number | | Höhe in Pixeln |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

OCR des vollständigen Bildschirms:
```json
{}
```

OCR eines Bereichs:
```json
{
  "region": { "x": 0, "y": 200, "width": 1080, "height": 300 }
}
```
