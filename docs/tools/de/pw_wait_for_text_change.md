# pw_wait_for_text_change

Warten, bis der Text eines Elements einer `contains`/`notContains`-Bedingung entspricht.

## Beschreibung

Pollt wiederholt den Textinhalt eines Elements und wartet, bis eine Bedingung erfüllt ist: entweder bis der Text eine bestimmte Zeichenkette enthält (`containsText`) oder bis der Text eine bestimmte Zeichenkette nicht mehr enthält (`notContainsText`). Beide Bedingungen können kombiniert werden. Das Polling erfolgt in konfigurierbaren Intervallen bis zum Ablauf des Timeouts.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| originalText | string | ✓ | — | Der ursprüngliche Textinhalt zum Vergleich |
| selector | string | ✓ | — | Ziel-Selektor, von dem der Text beobachtet wird |
| serial | string |  | — | Optionale Seriennummer des Geräts |
| timeoutMs | number |  | `5000` | Maximale Wartezeit in Millisekunden |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Mindestens eine der Bedingungen `containsText` oder `notContainsText` sollte angegeben werden
- Gibt `matched: false` zurück, wenn das Timeout abläuft, ohne dass die Bedingung erfüllt wurde

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button",
  "originalText": "Loading"
}
```
<!-- TOOL_EXAMPLES_END -->
