# adb_screenshot

Ein Screenshot des verbundenen Android-Geräts aufnehmen.

## Beschreibung

Nimmt den aktuellen Bildschirm auf und gibt ihn als base64-kodiertes PNG zurück. Optional kann auf einen bestimmten Bildschirmbereich zugeschnitten werden.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| outputPath | string | | Lokaler Pfad zum Speichern des Screenshots (optional — verwendet ein temporäres Verzeichnis, falls nicht angegeben) |
| region | object | | Auf einen bestimmten Bildschirmbereich in Pixeln zuschneiden |
| region.x | number | (bei region) | Linker Rand des Bereichs in Pixeln |
| region.y | number | (bei region) | Oberer Rand des Bereichs in Pixeln |
| region.width | number | (bei region) | Breite des Bereichs in Pixeln |
| region.height | number | (bei region) | Höhe des Bereichs in Pixeln |
| serial | string | | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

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
