# pw_get_console_log

Erfasste Konsolenprotokoll-Einträge aus der verbundenen WebView abrufen.

## Beschreibung

Gibt Konsolenprotokoll-Einträge zurück, die seit der letzten Verbindung oder Puffer-Leerung aus der verbundenen WebView erfasst wurden. Einträge enthalten Protokollstufe, Nachricht, Zeitstempel und Quellposition, falls verfügbar.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| limit | number | | 100 | Maximale Anzahl der zurückzugebenden Einträge (die neuesten) |
| level | string | | — | Nach Protokollstufe filtern (`log`, `info`, `warn`, `error`, `debug`). Gibt alle Stufen zurück, wenn weggelassen |
| packageName | string | | — | Optionaler Paketname (für zukünftige Verwendung reserviert) |

## Hinweise

- Die Protokollerfassung beginnt, sobald eine WebView-Verbindung hergestellt wird
- Verwenden Sie `pw_clear_console_log`, um den Puffer zurückzusetzen
- Der Puffer wird beim Trennen der Verbindung automatisch geleert

## Beispiele

```json
{ "limit": 50 }
```

```json
{ "level": "error", "limit": 20 }
```
