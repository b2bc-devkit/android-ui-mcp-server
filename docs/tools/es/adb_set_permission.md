# adb_set_permission

Concede o revoca un permiso de tiempo de ejecución de Android para una aplicación instalada.

## Descripción

Usa `adb shell pm grant/revoke <package> <permission>` internamente. El permiso debe estar declarado en el `AndroidManifest.xml` de la aplicación. Esta herramienta solo funciona para permisos de tipo `dangerous` (permisos de tiempo de ejecución); los permisos normal y signature no se pueden cambiar de esta manera.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| action | string | ✓ | `grant` para permitir el permiso, `revoke` para denegarlo |
| package | string | ✓ | Nombre del paquete de la aplicación, p. ej. `com.example.myapp` |
| permission | string | ✓ | Nombre completo del permiso, p. ej. `android.permission.CAMERA` |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
