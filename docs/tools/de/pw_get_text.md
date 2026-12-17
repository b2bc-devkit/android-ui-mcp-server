# pw_get_text

Den Textinhalt eines Elements in der WebView abrufen.

## Beschreibung

Lokalisiert das Element über die injizierte Playwright-Automatisierungs-Engine und gibt seinen vollständigen Textinhalt (`element.textContent`) zurück, ohne führende/nachfolgende Leerzeichen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-artiger Selektor |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
