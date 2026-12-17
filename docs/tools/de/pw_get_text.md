# pw_get_text

Den Textinhalt eines Elements in der WebView abrufen.

## Beschreibung

Lokalisiert das Element über die injizierte Playwright-Automatisierungs-Engine und gibt seinen vollständigen Textinhalt (`element.textContent`) zurück, ohne führende/nachfolgende Leerzeichen.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-artiger Selektor |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Beispiele

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
