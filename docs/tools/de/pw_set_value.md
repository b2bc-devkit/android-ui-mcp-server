# pw_set_value

Den Wert eines Eingabeelements in der WebView mit einem Playwright-artigen Selektor setzen.

## Beschreibung

Setzt die `.value`-Eigenschaft eines Eingabeelements direkt über die injizierte Playwright-Automatisierungs-Engine und löst die entsprechenden Ereignisse (`input`, `change`) aus. Im Gegensatz zu `pw_fill` ist dies niederschwelliger und kann einige Ereignishandler auf Framework-Ebene umgehen.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-artiger Selektor |
| value | string | ✓ | — | Auf dem Eingabeelement zu setzender Wert |
| timeout | number | | Browser-Standard | Playwright-Operation-Timeout in Millisekunden |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Bevorzugen Sie `pw_fill` für React/Angular/Vue-Eingaben, um die Änderungserkennung des Frameworks korrekt auszulösen
- Verwenden Sie `pw_set_value`, wenn direkte Eigenschaftszuweisung erforderlich ist

## Beispiele

```json
{ "selector": "input#quantity", "value": "5" }
```
