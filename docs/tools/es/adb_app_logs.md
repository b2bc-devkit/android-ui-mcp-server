# adb_app_logs

Obtiene registros completos y categorizados de una aplicación Android.

## Descripción

Recupera registros de múltiples fuentes y los organiza en categorías: registros de aplicación Java/Kotlin, registros de consola JavaScript de WebView/React Native/Capacitor, registros nativos C/C++ NDK, registros del sistema (ActivityManager, PackageManager) y registros de fallos (FATAL EXCEPTIONS, ANR, fallos nativos).

Soporta sondeo incremental (`incrementalMode`) para obtener solo los registros desde la última llamada — útil para monitoreo continuo sin entradas duplicadas.

El filtrado de registros usa `adb logcat` con filtrado basado en PID derivado del nombre del paquete, asegurando que solo se devuelvan los registros de la aplicación objetivo.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| count | number |  | Máximo de líneas de registro por categoría |
| package | string | ✓ | Nombre del paquete de la aplicación, p. ej. `com.example.myapp` |
| serial | string |  | Número de serie del dispositivo objetivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Los registros de WebView pueden contener entradas duplicadas si tanto `includeWebViewLogs` como `includeAppLogs` están habilitados.
- `incrementalMode` rastrea la marca de tiempo del último sondeo por paquete en memoria durante la vida útil de la sesión del servidor MCP.
- Use `since` para consultas históricas puntuales; use `incrementalMode` para bucles de sondeo repetidos.

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
