# pw_fill

Ein Eingabeelement mit einem Wert über einen Playwright-artigen Selektor ausfüllen.

## Beschreibung

Lokalisiert ein Eingabe-/Textarea-Element in der verbundenen WebView über die injizierte Playwright-Automatisierungs-Engine, leert es und tippt den angegebenen Wert ein.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-artiger Selektor für das Eingabeelement |
| serial | string |  | Optionale Seriennummer des Geräts |
| value | string | ✓ | In das Eingabefeld einzutragender Wert |
<!-- TOOL_PARAMETERS_END -->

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
