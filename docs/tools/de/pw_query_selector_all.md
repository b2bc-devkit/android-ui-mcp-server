# pw_query_selector_all

Alle DOM-Elemente finden, die einem Playwright-artigen Selektor in der WebView entsprechen.

## Beschreibung

Verwendet die injizierte Playwright-Automatisierungs-Engine, um alle Elemente zu lokalisieren, die dem Selektor entsprechen. Gibt eine Liste von Elementen mit ihren Eigenschaften, Attributen und Bounding-Boxen zurück.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-artiger Selektor (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
