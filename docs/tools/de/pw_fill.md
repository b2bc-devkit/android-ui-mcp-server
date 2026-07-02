# pw_fill

Ein Eingabeelement mit einem Wert über einen Playwright-artigen Selektor ausfüllen.

## Beschreibung

Lokalisiert ein Eingabe-/Textarea-Element in der verbundenen WebView über die injizierte Playwright-Automatisierungs-Engine, leert es und tippt den angegebenen Wert ein.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-artiger Selektor für das Eingabeelement |
| value | string | ✓ | — | In das Eingabefeld einzutragender Wert |
| timeout | number | | Browser-Standard | Playwright-Operation-Timeout in Millisekunden |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden. Erhöhen, wenn WebView oder Seite langsam reagiert |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Leert den vorhandenen Wert vor dem Ausfüllen
- Verwenden Sie `pw_press` mit `Enter` nach dem Ausfüllen, um Formulare abzusenden

## Beispiele

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
