# adb_logcat

Rohe Protokolle vom verbundenen Android-Gerät anzeigen.

## Beschreibung

Ruft die aktuelle Logcat-Ausgabe ab, optional gefiltert nach Protokollstufe, Paketname oder einer Logcat-Filter-Spezifikation. Wenn `packageName` angegeben wird und `strict` auf `true` gesetzt ist, werden nur Protokolle der PID dieser App zurückgegeben.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| lines | number | | 100 | Anzahl der abzurufenden aktuellen Protokollzeilen |
| filter | string | | — | Logcat-Filter-Spezifikation, z. B. `*:E` für nur Fehler, `MyTag:D *:S` für ein bestimmtes Tag |
| packageName | string | | — | Protokolle für ein bestimmtes App-Paket filtern |
| strict | boolean | | false | Wenn `true` und `packageName` gesetzt ist, ausschließlich nach der PID der App filtern |
| serial | string | | — | Optionale Seriennummer des Geräts |

## Filter-Beispiele

| Filter | Bedeutung |
|--------|---------|
| `*:E` | Nur Fehlerstufe und höher von jedem Tag |
| `MyTag:D *:S` | Debug von `MyTag`, alles andere unterdrücken |
| `ActivityManager:I *:S` | Nur Info vom ActivityManager |

## Beispiele

```json
{ "lines": 200, "filter": "*:E" }
```

```json
{
  "packageName": "com.example.app",
  "strict": true,
  "lines": 500
}
```
