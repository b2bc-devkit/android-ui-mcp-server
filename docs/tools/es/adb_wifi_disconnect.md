# adb_wifi_disconnect

Desconecta de un dispositivo ADB WiFi.

## Descripción

Desconecta una conexión ADB WiFi activa. Si no se proporciona IP, desconecta de todos los dispositivos WiFi conectados.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| host | string | ✓ | Dirección IP de la que desconectar. Omitir para desconectar de todos los dispositivos WiFi. |
| port | number | ✓ | Puerto ADB |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
