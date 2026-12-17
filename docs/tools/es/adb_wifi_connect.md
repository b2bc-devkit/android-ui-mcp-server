# adb_wifi_connect

Conecta a un dispositivo Android vía ADB WiFi.

## Descripción

Establece una conexión ADB a un dispositivo a través de la red. El dispositivo debe tener **Depuración inalámbrica** (Android 11+) o **ADB over WiFi** habilitado en Opciones de desarrollador.

Se puede usar `ip` o `host` indistintamente.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| host | string | ✓ | Nombre de host o dirección IP del dispositivo. Alias de `ip`. |
| port | number | ✓ | Puerto ADB en el dispositivo |
| serial | string |  | Número de serie opcional del dispositivo |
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
