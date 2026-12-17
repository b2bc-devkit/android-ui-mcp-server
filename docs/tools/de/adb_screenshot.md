# adb_screenshot

Ein Screenshot des verbundenen Android-Geräts aufnehmen.

## Beschreibung

Nimmt den aktuellen Bildschirm auf und gibt ihn als base64-kodiertes PNG zurück. Optional kann auf einen bestimmten Bildschirmbereich zugeschnitten werden.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| outputPath | string |  | Lokaler Pfad zum Speichern des Screenshots (optional — verwendet ein temporäres Verzeichnis, falls nicht angegeben) |
| quality | number |  | Optionale JPEG-Qualität (1-100). Falls angegeben, ist der mimeType als image/jpeg vorgesehen (derzeit wird weiterhin PNG zurückgegeben) |
| region | object |  | Auf einen bestimmten Bildschirmbereich in Pixeln zuschneiden |
| scale | number |  | Optionaler Skalierungsfaktor für den Screenshot |
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Gibt immer ein base64-kodiertes PNG zurück, unabhängig von `outputPath`.
- Verwenden Sie `region` für zugeschnittene Screenshots, z. B. um nur einen bestimmten UI-Element-Bereich zu erfassen.

## Beispiele

Vollbild:
```json
{}
```

Zugeschnittener Bereich:
```json
{
  "region": { "x": 0, "y": 0, "width": 400, "height": 200 }
}
```
