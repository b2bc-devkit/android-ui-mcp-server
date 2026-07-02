# adb_wifi_disconnect

Desconecta de un dispositivo ADB WiFi.

## Descripción

Desconecta una conexión ADB WiFi activa. Si no se proporciona IP, desconecta de todos los dispositivos WiFi conectados.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| ip | string | | — | Dirección IP de la que desconectar. Omitir para desconectar de todos los dispositivos WiFi. |
| port | number | | 5555 | Puerto ADB |

## Ejemplos

Desconectar de un dispositivo específico:
```json
{ "ip": "192.168.1.100" }
```

Desconectar de todos los dispositivos WiFi:
```json
{}
```
