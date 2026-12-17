# adb_wifi_connect

Verbindung mit einem Android-Gerät über ADB WiFi herstellen.

## Beschreibung

Stellt eine ADB-Verbindung zu einem Gerät über das Netzwerk her. Auf dem Gerät muss **Kabelloses Debugging** (Android 11+) oder **ADB über WiFi** in den Entwickleroptionen aktiviert sein.

Entweder `ip` oder `host` kann austauschbar verwendet werden.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| host | string | ✓ | Hostname oder IP-Adresse des Geräts. Alias für `ip`. |
| port | number | ✓ | ADB-Port auf dem Gerät |
| serial | string |  | Optionale Seriennummer des Geräts |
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
