# adb_get_permissions

Lista todos los permisos declarados y solicitados por un paquete, incluyendo el estado de concesión.

## Descripción

Devuelve todos los permisos declarados en el `AndroidManifest.xml` de la aplicación, si cada uno está concedido o denegado, y el tipo de permiso (`dangerous`, `normal`, `signature`, o `unknown`).

Útil para depurar problemas relacionados con permisos sin leer el ruido de logcat.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Nombre del paquete, p. ej. `com.example.app` |
| serial | string | | Número de serie del dispositivo (opcional, usa el primer dispositivo si se omite) |

## Ejemplos

```json
{ "packageName": "com.example.app" }
```
