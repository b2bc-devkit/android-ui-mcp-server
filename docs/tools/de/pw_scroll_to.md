# pw_scroll_to

Ein Element (oder die Seite) zu einer absoluten Position scrollen mittels `element.scrollTo()`.

## Beschreibung

Setzt die Scroll-Position auf exakte x/y-Koordinaten. Wenn kein Selektor angegeben wird, wird das Scroll-Element des Dokuments verwendet. Beispielsweise scrollt `pw_scroll_to` mit `x: 0, y: 0` zurück zum Anfang der Seite.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | | — | CSS/Playwright-Selektor des scrollbaren Elements (optional — Standard: Seite) |
| x | number | | — | Absolute horizontale Scroll-Position in Pixeln |
| y | number | | — | Absolute vertikale Scroll-Position in Pixeln |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Setzt die Scroll-Position auf exakte Koordinaten (im Gegensatz zu `pw_scroll`, das relativ scrollt)
- Ohne Selektor wird das Dokument-Scroll-Element verwendet

## Beispiele

```json
{ "x": 0, "y": 0 }
```

```json
{ "selector": ".scroll-container", "y": 1000 }
```
