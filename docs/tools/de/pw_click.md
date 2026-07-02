# pw_click

Auf ein Element in einer WebView mit einem Playwright-artigen Selektor klicken.

## Beschreibung

Lokalisiert das Element über die injizierte Playwright-Automatisierungs-Engine und klickt darauf. Unterstützt alle Playwright-Selektor-Typen einschließlich CSS, XPath, Text- und Rollen-Selektoren.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-artiger Selektor (CSS, XPath, `text=`, `role=`, etc.) |
| timeout | number | | Browser-Standard | Playwright-Operation-Timeout in Millisekunden |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden. Erhöhen, wenn WebView oder Seite langsam reagiert |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Verwenden Sie `timeout`, um zu steuern, wie lange Playwright darauf wartet, dass das Element klickbar wird
- Verwenden Sie `timeoutMs`, um zu steuern, wie lange auf die Antwort des injizierten Skripts gewartet wird

## Beispiele

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
