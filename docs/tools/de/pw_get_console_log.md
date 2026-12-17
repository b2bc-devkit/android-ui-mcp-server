# pw_get_console_log

Erfasste Konsolenprotokoll-Einträge aus der verbundenen WebView abrufen.

## Beschreibung

Gibt Konsolenprotokoll-Einträge zurück, die seit der letzten Verbindung oder Puffer-Leerung aus der verbundenen WebView erfasst wurden. Einträge enthalten Protokollstufe, Nachricht, Zeitstempel und Quellposition, falls verfügbar.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Die Protokollerfassung beginnt, sobald eine WebView-Verbindung hergestellt wird
- Verwenden Sie `pw_clear_console_log`, um den Puffer zurückzusetzen
- Der Puffer wird beim Trennen der Verbindung automatisch geleert

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
