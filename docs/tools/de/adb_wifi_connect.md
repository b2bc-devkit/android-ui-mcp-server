# adb_wifi_connect

Verbindung mit einem Android-Gerät über ADB WiFi herstellen.

## Beschreibung

Stellt eine ADB-Verbindung zu einem Gerät über das Netzwerk her. Auf dem Gerät muss **Kabelloses Debugging** (Android 11+) oder **ADB über WiFi** in den Entwickleroptionen aktiviert sein.

Entweder `ip` oder `host` kann austauschbar verwendet werden.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| ip | string | (oder host) | — | IP-Adresse des Geräts, z. B. `192.168.1.100`. Kann Port enthalten: `192.168.1.100:5555`. Alias für `host`. |
| host | string | (oder ip) | — | Hostname oder IP-Adresse des Geräts. Alias für `ip`. |
| port | number | | 5555 | ADB-Port auf dem Gerät |

## Beispiele

```json
{ "ip": "192.168.1.100" }
```

```json
{ "host": "192.168.1.100", "port": 5555 }
```
