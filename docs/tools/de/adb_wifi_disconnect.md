# adb_wifi_disconnect

Verbindung zu einem ADB WiFi-Gerät trennen.

## Beschreibung

Trennt eine aktive ADB WiFi-Verbindung. Wenn keine IP angegeben wird, werden alle verbundenen WiFi-Geräte getrennt.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| host | string | ✓ | IP-Adresse, von der getrennt werden soll. Weglassen, um alle WiFi-Geräte zu trennen. |
| port | number | ✓ | ADB-Port |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
