# adb_wifi_connect

Połącz się z urządzeniem Android przez ADB WiFi.

## Opis

Nawiązuje połączenie ADB z urządzeniem przez sieć. Urządzenie musi mieć włączone **Debugowanie bezprzewodowe** (Android 11+) lub **ADB over WiFi** w Opcjach programisty.

Można używać zamiennie `ip` lub `host`.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| ip | string | (lub host) | — | Adres IP urządzenia, np. `192.168.1.100`. Może zawierać port: `192.168.1.100:5555`. Alias dla `host`. |
| host | string | (lub ip) | — | Nazwa hosta lub adres IP urządzenia. Alias dla `ip`. |
| port | number | | 5555 | Port ADB na urządzeniu |

## Przykłady

```json
{ "ip": "192.168.1.100" }
```

```json
{ "host": "192.168.1.100", "port": 5555 }
```
