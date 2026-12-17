# adb_clear_app_data

Borra los datos de usuario y la caché de una aplicación usando `adb shell pm clear`.

## Descripción

Equivalente a ir a **Ajustes → Aplicaciones → [App] → Borrar almacenamiento**. La aplicación se restablece a su estado de fábrica: todos los archivos, bases de datos, SharedPreferences y caché son eliminados. La aplicación no se desinstala; permanece instalada sin datos de usuario.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| package | string | ✓ | Nombre del paquete de la aplicación a borrar, p. ej. `com.example.myapp` |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Esta acción es irreversible — todos los datos de la aplicación serán eliminados permanentemente.
- La aplicación no se detendrá antes de borrar; Android maneja esto automáticamente.

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
