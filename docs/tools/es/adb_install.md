# adb_install

Instala un archivo APK en el dispositivo Android conectado.

## Descripción

Instala el APK dado usando `adb install`. Soporta la reinstalación sobre una versión existente (conservando datos) y la concesión automática de todos los permisos de tiempo de ejecución en el momento de la instalación.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| apkPath | string | ✓ | Ruta al archivo APK a instalar |
| replace | boolean |  | Reinstalar si ya está instalado (conserva los datos) |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "apkPath": "/path/to/app-debug.apk"
}
```
<!-- TOOL_EXAMPLES_END -->
