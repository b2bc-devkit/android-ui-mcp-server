# ui_grant_permission

Concede un permiso de tiempo de ejecución a una aplicación vía un diálogo del sistema o ADB.

## Descripción

Intenta conceder un permiso de tiempo de ejecución a una aplicación. Primero intenta encontrar y hacer clic en el botón apropiado en un diálogo de permisos visible. Si no hay ningún diálogo presente, recurre a `adb shell pm grant`.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Nombre del paquete de la aplicación, p. ej. `com.example.myapp` |
| permission | string | ✓ | Nombre completo del permiso, p. ej. `android.permission.CAMERA` |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.ACCESS_FINE_LOCATION"
}
```
