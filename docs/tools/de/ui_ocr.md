# ui_ocr

Text vom Bildschirm mit OCR (Optical Character Recognition) extrahieren.

## Beschreibung

Nimmt einen Screenshot auf und führt OCR aus, um sichtbaren Text vom Bildschirm oder einem bestimmten Bereich zu extrahieren. Gibt Text zusammen mit Bounding-Box-Koordinaten für jeden erkannten Textblock zurück.

Nützlich zum Lesen von Text, der in Bildern, benutzerdefinierten Schriftarten oder dynamisch gezeichneten Ansichten gerendert wird, bei denen der UIAutomator-Accessibility-Baum keine Textattribute hat.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| language | string |  | `eng` | OCR-Sprachcode (Standard: eng). Beispiele: eng, pol, deu, fra, spa |
| region | object |  | — | Vor der OCR auf einen bestimmten Bildschirmbereich zuschneiden |
| returnWords | boolean |  | `false` | Wort-Level-Begrenzungsrahmen im Ergebnis einschließen (Standard: false) |
| serial | string |  | — | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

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
