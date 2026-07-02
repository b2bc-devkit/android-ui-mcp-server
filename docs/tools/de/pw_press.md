# pw_press

Eine Tastaturtaste im Kontext eines ausgewählten Elements in der WebView drücken.

## Beschreibung

Lokalisiert das Element über die injizierte Playwright-Automatisierungs-Engine und drückt die angegebene Tastaturtaste. Nützlich zum Absenden von Formularen (Enter), Umschalten von Checkboxen (Space) oder Auslösen von Tastenkombinationen.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-artiger Selektor für das Zielelement |
| key | string | ✓ | — | Zu drückende Tastaturtaste (z. B. `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| timeout | number | | Browser-Standard | Playwright-Operation-Timeout in Millisekunden |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Beispiele

```json
{ "selector": "input[type='text']", "key": "Enter" }
```

```json
{ "selector": "#search", "key": "Escape" }
```
