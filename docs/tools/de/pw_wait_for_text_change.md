# pw_wait_for_text_change

Warten, bis der Text eines Elements einer `contains`/`notContains`-Bedingung entspricht.

## Beschreibung

Pollt wiederholt den Textinhalt eines Elements und wartet, bis eine Bedingung erfüllt ist: entweder bis der Text eine bestimmte Zeichenkette enthält (`containsText`) oder bis der Text eine bestimmte Zeichenkette nicht mehr enthält (`notContainsText`). Beide Bedingungen können kombiniert werden. Das Polling erfolgt in konfigurierbaren Intervallen bis zum Ablauf des Timeouts.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | | body | Ziel-Selektor, von dem der Text beobachtet wird |
| containsText | string | | — | Warten, bis der Text diese Zeichenkette enthält |
| notContainsText | string | | — | Warten, bis der Text diese Zeichenkette nicht mehr enthält |
| timeoutMs | number | ✓ | — | Maximale Wartezeit in Millisekunden |
| pollIntervalMs | number | | 3000 | Polling-Intervall in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Mindestens eine der Bedingungen `containsText` oder `notContainsText` sollte angegeben werden
- Gibt `matched: false` zurück, wenn das Timeout abläuft, ohne dass die Bedingung erfüllt wurde

## Beispiele

```json
{
  "selector": ".status",
  "containsText": "Ready",
  "timeoutMs": 30000
}
```

```json
{
  "selector": "#loading",
  "notContainsText": "Loading",
  "timeoutMs": 60000,
  "pollIntervalMs": 2000
}
```
