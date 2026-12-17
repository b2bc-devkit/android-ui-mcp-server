# adb_get_memory_usage

Speichernutzungsstatistiken für eine Android-App abrufen.

## Beschreibung

Gibt eine PSS-Aufschlüsselung (Proportional Set Size) zurück, einschließlich Native-Heap, Dalvik-Heap, Grafik, Stack und Gesamtspeicher. Alle Werte sind in Kilobyte.

Verwendet intern `adb shell dumpsys meminfo <packageName>`.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| packageName | string | ✓ | App-Paketname, z. B. `com.example.myapp` |
| serial | string | | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Beispiele

```json
{ "packageName": "com.example.myapp" }
```
