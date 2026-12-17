# ui_screenshot_region

Einen Screenshot eines bestimmten Bildschirmbereichs aufnehmen.

## Beschreibung

Nimmt einen Screenshot des gesamten Bildschirms auf und schneidet ihn auf den angegebenen Pixelbereich zu. Gibt ein base64-kodiertes PNG zurück. Nützlich zum Erfassen bestimmter Bereiche ohne einen UI-Element-Selektor.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| height | number | ✓ | Höhe des Bereichs in Pixeln |
| serial | string |  | Optionale Seriennummer des Geräts |
| width | number | ✓ | Breite des Bereichs in Pixeln |
| x | number | ✓ | Linker Rand des Bereichs in Pixeln |
| y | number | ✓ | Oberer Rand des Bereichs in Pixeln |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
