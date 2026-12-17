# pw_find_interactive

Interaktive Elemente in einer WebView finden, optional mit React-Handler-Metadaten.

## Beschreibung

Durchsucht das DOM nach interaktiven Elementen (Buttons, Inputs, Links, etc.) und gibt deren Tag, Text, CSS-Pfad, Bounding-Rect und erkannte React-Handler-Typen zurück. Die Ergebnisse können nach Elementtyp gefiltert werden. Probiert React-Props aus, um festzustellen, ob Handler wie `onClick`, `onContextMenu`, `onChange` usw. vorhanden sind.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Es werden maximal 300 Elemente zurückgegeben
- Der Filter `context-menu-targets` gibt nur Elemente mit `onContextMenu`-Handler zurück

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
