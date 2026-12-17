# pw_click

Auf ein Element in einer WebView mit einem Playwright-artigen Selektor klicken.

## Beschreibung

Lokalisiert das Element über die injizierte Playwright-Automatisierungs-Engine und klickt darauf. Unterstützt alle Playwright-Selektor-Typen einschließlich CSS, XPath, Text- und Rollen-Selektoren.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-artiger Selektor (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Verwenden Sie `timeout`, um zu steuern, wie lange Playwright darauf wartet, dass das Element klickbar wird
- Verwenden Sie `timeoutMs`, um zu steuern, wie lange auf die Antwort des injizierten Skripts gewartet wird

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
