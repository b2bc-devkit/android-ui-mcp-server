# adb_push

Envía un archivo de la máquina local al dispositivo Android conectado.

## Descripción

Transfiere un archivo local al sistema de archivos del dispositivo usando `adb push`.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Ruta local del archivo a enviar |
| remotePath | string | ✓ | Ruta remota en el dispositivo donde se debe guardar el archivo |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
