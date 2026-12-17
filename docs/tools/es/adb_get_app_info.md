# adb_get_app_info

Obtiene información detallada sobre una aplicación Android instalada.

## Descripción

Devuelve el nombre de versión, el código de versión, la ruta de instalación, el directorio de datos, los APK divididos y los permisos declarados. Usa `adb shell dumpsys package` y `adb shell pm path` internamente.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| package | string | ✓ | Nombre del paquete de la aplicación, p. ej. `com.example.myapp` |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
