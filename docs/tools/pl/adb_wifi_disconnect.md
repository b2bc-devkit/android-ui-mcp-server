# adb_wifi_disconnect

Odłącz się od urządzenia ADB WiFi.

## Opis

Rozłącza aktywne połączenie ADB WiFi. Jeśli nie podano adresu IP, rozłącza wszystkie połączone urządzenia WiFi.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| host | string | ✓ | Adres IP, od którego się odłączyć. Pomiń, aby odłączyć wszystkie urządzenia WiFi. |
| port | number | ✓ | Port ADB |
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
