# pw_query_selector

Das erste DOM-Element finden, das einem Playwright-artigen Selektor in der WebView entspricht.

## Beschreibung

Verwendet die injizierte Playwright-Automatisierungs-Engine, um das erste Element zu lokalisieren, das dem Selektor entspricht. Gibt die Eigenschaften, Attribute und die Bounding-Box des Elements zurück.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-artiger Selektor (CSS, XPath, `text=`, `role=`, etc.) |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Beispiele

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
