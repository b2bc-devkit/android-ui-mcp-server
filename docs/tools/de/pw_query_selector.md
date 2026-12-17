# pw_query_selector

Das erste DOM-Element finden, das einem Playwright-artigen Selektor in der WebView entspricht.

## Beschreibung

Verwendet die injizierte Playwright-Automatisierungs-Engine, um das erste Element zu lokalisieren, das dem Selektor entspricht. Gibt die Eigenschaften, Attribute und die Bounding-Box des Elements zurück.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-artiger Selektor (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
