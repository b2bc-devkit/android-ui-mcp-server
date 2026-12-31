# adb_hot_reload

Recarga en caliente un APK reconstruido, preservando los datos y permisos de la aplicación.

## Descripción

Instala el nuevo APK sobre la instalación existente (conservando los datos y permisos de la aplicación), luego detiene y relanza la aplicación. Esto es más rápido que una reinstalación completa y evita perder datos de usuario o tener que volver a conceder permisos.

La herramienta almacena en caché el último `apkPath` y `packageName` usados en memoria durante la vida útil de la sesión del servidor MCP. En llamadas repetidas dentro de la misma sesión puede omitir ambos y se reutilizarán los valores en caché — simplemente llame a `adb_hot_reload` sin argumentos después de la primera llamada.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| apkPath | string |  | Local path to the rebuilt APK. Optional after the first call — the last used path per package is cached for the server session |
| package | string |  | Nombre del paquete de la aplicación. Requerido en la primera llamada; se almacena en caché para llamadas posteriores. |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Si la aplicación aún no ha sido instalada, la herramienta recurre a una instalación nueva.
- El almacenamiento en caché solo dura la sesión actual del servidor MCP; reinicie el servidor para restablecerlo.

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
