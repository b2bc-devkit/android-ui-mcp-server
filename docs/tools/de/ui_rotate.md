# ui_rotate

Den Bildschirm des Geräts drehen.

## Beschreibung

Setzt die Bildschirmausrichtung auf Hochformat, Querformat oder automatischen Rotationsmodus.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| direction | string | ✓ | Zielrichtung der Drehung. Zulässige Werte: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
