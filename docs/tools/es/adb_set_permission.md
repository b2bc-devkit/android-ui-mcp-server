# adb_set_permission

Concede o revoca un permiso de tiempo de ejecución de Android para una aplicación instalada.

## Descripción

Usa `adb shell pm grant/revoke <package> <permission>` internamente. El permiso debe estar declarado en el `AndroidManifest.xml` de la aplicación. Esta herramienta solo funciona para permisos de tipo `dangerous` (permisos de tiempo de ejecución); los permisos normal y signature no se pueden cambiar de esta manera.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Nombre del paquete de la aplicación, p. ej. `com.example.myapp` |
| permission | string | ✓ | — | Nombre completo del permiso, p. ej. `android.permission.CAMERA` |
| action | string | | `grant` | `grant` para permitir el permiso, `revoke` para denegarlo |
| serial | string | | — | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |

## Ejemplos

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
