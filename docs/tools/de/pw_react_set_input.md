# pw_react_set_input

Wert in einem React-kontrollierten Input über nativen Setter und ausgelöste input/change-Events setzen.

## Beschreibung

Setzt den Wert eines Eingabefelds in einer React-Anwendung, indem der native Property-Setter verwendet und anschließend `input`- und `change`-Events ausgelöst werden. Dies ist der empfohlene Ansatz für React-kontrollierte Inputs, da ein direktes Setzen von `value` allein von React nicht erkannt wird. Der native Setter umgeht Reacts Überschreibung und die Events informieren React über die Änderung.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor für das Eingabefeld |
| serial | string |  | Optionale Seriennummer des Geräts |
| value | string | ✓ | Zu setzender Wert |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Verwendet den nativen Property-Setter, um Reacts Überschreibung zu umgehen
- Standardmäßig werden `input`- und `change`-Events ausgelöst

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "input[name='email']",
  "value": "user@example.com"
}
```
<!-- TOOL_EXAMPLES_END -->
