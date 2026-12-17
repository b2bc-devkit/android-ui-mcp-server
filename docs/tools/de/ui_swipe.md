# ui_swipe

Eine Wischgeste auf dem Bildschirm des Android-Geräts ausführen.

## Beschreibung

Simuliert eine Wischgeste von einer Koordinate zu einer anderen. Kann für Scrollen, Wischen von Karten, Verwerfen von Benachrichtigungen und andere gestenbasierte Interaktionen verwendet werden.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| durationMs | number |  | Wischdauer in Millisekunden (Standard: 300) |
| serial | string |  | Optionale Seriennummer des Geräts |
| x1 | number | ✓ | X-Startkoordinate in Pixeln |
| x2 | number | ✓ | X-Endkoordinate in Pixeln |
| y1 | number | ✓ | Y-Startkoordinate in Pixeln |
| y2 | number | ✓ | Y-Endkoordinate in Pixeln |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x1": 540,
  "y1": 1400,
  "x2": 540,
  "y2": 400
}
```
<!-- TOOL_EXAMPLES_END -->
