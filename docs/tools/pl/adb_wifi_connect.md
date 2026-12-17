# adb_wifi_connect

Połącz się z urządzeniem Android przez ADB WiFi.

## Opis

Nawiązuje połączenie ADB z urządzeniem przez sieć. Urządzenie musi mieć włączone **Debugowanie bezprzewodowe** (Android 11+) lub **ADB over WiFi** w Opcjach programisty.

Można używać zamiennie `ip` lub `host`.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| host | string | ✓ | Nazwa hosta lub adres IP urządzenia. Alias dla `ip`. |
| port | number | ✓ | Port ADB na urządzeniu |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
