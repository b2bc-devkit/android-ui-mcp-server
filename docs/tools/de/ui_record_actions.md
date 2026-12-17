# ui_record_actions

Aufzeichnung von UI-Interaktionsereignissen auf dem Gerät starten oder stoppen.

## Beschreibung

Startet eine Aufnahmesitzung, die vom Benutzer initiierte UI-Interaktionen (Taps, Wischgesten, Tastendrücke, Texteingaben) aus dem Ereignisstrom des Geräts erfasst. Die Aufnahme kann anschließend mit `ui_play_actions` wiedergegeben werden.

Physische Interaktionen werden über `getevent` erfasst, sodass auch Ereignisse, die während der Aufnahme durch ADB-Tools initiiert wurden, aufgezeichnet werden.

### Aktionen

| Aktion | Beschreibung |
|--------|-------------|
| `start` | Eine neue Aufnahmesitzung starten |
| `stop` | Die aktive Aufnahmesitzung beenden und die aufgezeichneten Aktionen zurückgeben |
| `status` | Prüfen, ob derzeit eine Aufnahme aktiv ist |

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
