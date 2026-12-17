# adb_get_app_info

Obtiene información detallada sobre una aplicación Android instalada.

## Descripción

Devuelve el nombre de versión, el código de versión, la ruta de instalación, el directorio de datos, los APK divididos y los permisos declarados. Usa `adb shell dumpsys package` y `adb shell pm path` internamente.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Nombre del paquete de la aplicación, p. ej. `com.example.myapp` |
| serial | string | | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |

## Ejemplos

```json
{ "packageName": "com.example.myapp" }
```
