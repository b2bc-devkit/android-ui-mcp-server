# pw_get_react_fiber_key

Den internen React-Fiber-Key-Präfix der aktuellen WebView automatisch ermitteln.

## Beschreibung

React fügt DOM-Elementen interne Eigenschaften wie `__reactProps$<key>` und `__reactFiber$<key>` hinzu, wobei `<key>` eine zufällige Zeichenkette ist, die sich bei jedem App-Neubau/Neuinstallation ändert. Dieses Tool inspiziert das erste Kindelement von `#root` (oder `document.body`) und gibt alle gefundenen React-internen Schlüssel sowie den gemeinsamen Fiber-Key-Präfix zurück. Ein einzelner Aufruf ersetzt das manuelle Discovery-Muster mit `pw_eval`.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-artiger Selektor |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Der Fiber-Key ändert sich bei jedem App-Neubau/Neuinstallation
- Der zurückgegebene `fiberKeyPrefix` kann mit `pw_eval` verwendet werden

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
