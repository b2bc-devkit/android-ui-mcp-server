# adb_pull

Extrae un archivo del dispositivo Android conectado a la máquina local.

## Descripción

Transfiere un archivo del sistema de archivos del dispositivo a una ruta local usando `adb pull`.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Ruta local donde se debe guardar el archivo |
| remotePath | string | ✓ | Ruta en el dispositivo, p. ej. `/sdcard/DCIM/photo.jpg` |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
