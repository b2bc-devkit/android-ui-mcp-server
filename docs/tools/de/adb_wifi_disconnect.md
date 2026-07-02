# adb_wifi_disconnect

Verbindung zu einem ADB WiFi-Gerät trennen.

## Beschreibung

Trennt eine aktive ADB WiFi-Verbindung. Wenn keine IP angegeben wird, werden alle verbundenen WiFi-Geräte getrennt.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| ip | string | | — | IP-Adresse, von der getrennt werden soll. Weglassen, um alle WiFi-Geräte zu trennen. |
| port | number | | 5555 | ADB-Port |

## Beispiele

Verbindung zu einem bestimmten Gerät trennen:
```json
{ "ip": "192.168.1.100" }
```

Alle WiFi-Geräte trennen:
```json
{}
```
