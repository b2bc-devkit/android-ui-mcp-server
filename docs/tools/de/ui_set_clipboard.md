# ui_set_clipboard

Den Inhalt der Android-Zwischenablage auf einen bestimmten Textwert setzen.

## Beschreibung

Schreibt den angegebenen Text in die Zwischenablage des Geräts. Der Text kann anschließend vom Benutzer oder durch Automatisierung mit Ctrl+V / `ui_press_key paste` eingefügt werden.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| text | string | ✓ | Text, der in die Zwischenablage geschrieben werden soll |
| serial | string | | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Beispiele

```json
{ "text": "Hello from clipboard!" }
```
