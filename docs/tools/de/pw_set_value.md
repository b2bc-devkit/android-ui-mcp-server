# pw_set_value

Den Wert eines Eingabeelements in der WebView mit einem Playwright-artigen Selektor setzen.

## Beschreibung

Setzt die `.value`-Eigenschaft eines Eingabeelements direkt über die injizierte Playwright-Automatisierungs-Engine und löst die entsprechenden Ereignisse (`input`, `change`) aus. Im Gegensatz zu `pw_fill` ist dies niederschwelliger und kann einige Ereignishandler auf Framework-Ebene umgehen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-artiger Selektor |
| serial | string |  | Optionale Seriennummer des Geräts |
| value | string | ✓ | Auf dem Eingabeelement zu setzender Wert |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Bevorzugen Sie `pw_fill` für React/Angular/Vue-Eingaben, um die Änderungserkennung des Frameworks korrekt auszulösen
- Verwenden Sie `pw_set_value`, wenn direkte Eigenschaftszuweisung erforderlich ist

## Beispiele

```json
{ "selector": "input#quantity", "value": "5" }
```
