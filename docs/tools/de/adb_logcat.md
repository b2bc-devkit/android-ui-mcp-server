# adb_logcat

Rohe Protokolle vom verbundenen Android-Gerät anzeigen.

## Beschreibung

Ruft die aktuelle Logcat-Ausgabe ab, optional gefiltert nach Protokollstufe, Paketname oder einer Logcat-Filter-Spezifikation. Wenn `packageName` angegeben wird und `strict` auf `true` gesetzt ist, werden nur Protokolle der PID dieser App zurückgegeben.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| count | number |  | Anzahl der abzurufenden aktuellen Protokollzeilen |
| filter | string |  | Logcat-Filter-Spezifikation, z. B. `*:E` für nur Fehler, `MyTag:D *:S` für ein bestimmtes Tag |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Filter-Beispiele

| Filter | Bedeutung |
|--------|---------|
| `*:E` | Nur Fehlerstufe und höher von jedem Tag |
| `MyTag:D *:S` | Debug von `MyTag`, alles andere unterdrücken |
| `ActivityManager:I *:S` | Nur Info vom ActivityManager |

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "count": 100,
  "filter": "*:E"
}
```
<!-- TOOL_EXAMPLES_END -->
