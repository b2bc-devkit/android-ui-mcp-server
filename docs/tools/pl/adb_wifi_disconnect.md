# adb_wifi_disconnect

Odłącz się od urządzenia ADB WiFi.

## Opis

Rozłącza aktywne połączenie ADB WiFi. Jeśli nie podano adresu IP, rozłącza wszystkie połączone urządzenia WiFi.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| ip | string | | — | Adres IP, od którego się odłączyć. Pomiń, aby odłączyć wszystkie urządzenia WiFi. |
| port | number | | 5555 | Port ADB |

## Przykłady

Odłącz od konkretnego urządzenia:
```json
{ "ip": "192.168.1.100" }
```

Odłącz od wszystkich urządzeń WiFi:
```json
{}
```
