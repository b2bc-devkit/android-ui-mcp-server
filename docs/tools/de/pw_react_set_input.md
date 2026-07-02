# pw_react_set_input

Wert in einem React-kontrollierten Input über nativen Setter und ausgelöste input/change-Events setzen.

## Beschreibung

Setzt den Wert eines Eingabefelds in einer React-Anwendung, indem der native Property-Setter verwendet und anschließend `input`- und `change`-Events ausgelöst werden. Dies ist der empfohlene Ansatz für React-kontrollierte Inputs, da ein direktes Setzen von `value` allein von React nicht erkannt wird. Der native Setter umgeht Reacts Überschreibung und die Events informieren React über die Änderung.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selektor für das Eingabefeld |
| value | string | ✓ | — | Zu setzender Wert |
| events | string[] | | ["input", "change"] | Events, die nach dem Setzen ausgelöst werden |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Verwendet den nativen Property-Setter, um Reacts Überschreibung zu umgehen
- Standardmäßig werden `input`- und `change`-Events ausgelöst

## Beispiele

```json
{ "selector": "#email", "value": "user@example.com" }
```

```json
{ "selector": "input[name='username']", "value": "testuser", "events": ["input"] }
```
