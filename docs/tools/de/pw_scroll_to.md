# pw_scroll_to

Ein Element (oder die Seite) zu einer absoluten Position scrollen mittels `element.scrollTo()`.

## Beschreibung

Setzt die Scroll-Position auf exakte x/y-Koordinaten. Wenn kein Selektor angegeben wird, wird das Scroll-Element des Dokuments verwendet. Beispielsweise scrollt `pw_scroll_to` mit `x: 0, y: 0` zurück zum Anfang der Seite.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| x | number | ✓ | Absolute horizontale Scroll-Position in Pixeln |
| y | number | ✓ | Absolute vertikale Scroll-Position in Pixeln |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Setzt die Scroll-Position auf exakte Koordinaten (im Gegensatz zu `pw_scroll`, das relativ scrollt)
- Ohne Selektor wird das Dokument-Scroll-Element verwendet

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 100,
  "y": 200
}
```
<!-- TOOL_EXAMPLES_END -->
