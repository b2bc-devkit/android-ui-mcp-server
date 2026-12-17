# adb_uninstall

Desinstala una aplicación del dispositivo Android conectado.

## Descripción

Elimina la aplicación especificada del dispositivo usando `adb uninstall`. Opcionalmente conserva los directorios de datos y caché de la aplicación después de la desinstalación.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| keepData | boolean |  | Conservar los directorios de datos y caché de la aplicación después de la desinstalación |
| package | string | ✓ | Nombre del paquete de la aplicación a desinstalar, p. ej. `com.example.app` |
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
