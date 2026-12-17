# pw_clear_console_log

Den erfassten Konsolenprotokoll-Puffer für die verbundene WebView leeren.

## Beschreibung

Setzt den im Speicher befindlichen Konsolenprotokoll-Puffer zurück, der Einträge aus der verbundenen WebView sammelt. Nach dem Leeren gibt `pw_get_console_log` nur Einträge zurück, die nach diesem Aufruf protokolliert wurden.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | Optionaler Paketname (für zukünftige Verwendung reserviert) |

## Beispiele

```json
{}
```
