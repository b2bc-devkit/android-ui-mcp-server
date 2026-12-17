# pw_scroll_into_view

Ein Element in den sichtbaren Viewport scrollen mittels `element.scrollIntoView()`.

## Beschreibung

Scrollt ein Element in die Mitte des sichtbaren Viewports mit sanftem Scrollverhalten. Nützlich, um Elemente, die sich außerhalb des sichtbaren Bereichs befinden, vor der Interaktion in den Sichtbereich zu bringen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS/Playwright-Selektor des Elements, das in den Viewport gescrollt werden soll |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Das Element wird in die Mitte des Viewports gescrollt
- Verwendet sanftes Scrollverhalten (`smooth`)

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
