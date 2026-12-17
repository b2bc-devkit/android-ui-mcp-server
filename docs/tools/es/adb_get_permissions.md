# adb_get_permissions

Lista todos los permisos declarados y solicitados por un paquete, incluyendo el estado de concesión.

## Descripción

Devuelve todos los permisos declarados en el `AndroidManifest.xml` de la aplicación, si cada uno está concedido o denegado, y el tipo de permiso (`dangerous`, `normal`, `signature`, o `unknown`).

Útil para depurar problemas relacionados con permisos sin leer el ruido de logcat.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| package | string | ✓ | Nombre del paquete, p. ej. `com.example.app` |
| serial | string |  | Número de serie del dispositivo (opcional, usa el primer dispositivo si se omite) |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
