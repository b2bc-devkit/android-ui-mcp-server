# adb_app_logs

Obtiene registros completos y categorizados de una aplicación Android.

## Descripción

Recupera registros de múltiples fuentes y los organiza en categorías: registros de aplicación Java/Kotlin, registros de consola JavaScript de WebView/React Native/Capacitor, registros nativos C/C++ NDK, registros del sistema (ActivityManager, PackageManager) y registros de fallos (FATAL EXCEPTIONS, ANR, fallos nativos).

Soporta sondeo incremental (`incrementalMode`) para obtener solo los registros desde la última llamada — útil para monitoreo continuo sin entradas duplicadas.

El filtrado de registros usa `adb logcat` con filtrado basado en PID derivado del nombre del paquete, asegurando que solo se devuelvan los registros de la aplicación objetivo.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Nombre del paquete de la aplicación, p. ej. `com.example.myapp` |
| lines | number | | 200 | Máximo de líneas de registro por categoría |
| logLevel | string | | `DEBUG` | Nivel mínimo: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Incluir registros de aplicación Java/Kotlin |
| includeWebViewLogs | boolean | | true | Incluir registros de consola JS de WebView/React Native |
| includeNativeLogs | boolean | | true | Incluir registros nativos C/C++ NDK |
| includeSystemLogs | boolean | | true | Incluir registros del sistema relacionados con la aplicación |
| includeCrashLogs | boolean | | true | Incluir registros de fallos y trazas de pila |
| since | string | | — | Solo devolver registros desde esta marca de tiempo (p. ej. `"MM-DD HH:MM:SS.mmm"`, o relativa como `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Solo devolver registros desde la última llamada a esta herramienta para este paquete |
| clearBuffer | boolean | | false | Limpiar el búfer de logcat antes de leer |
| serial | string | | — | Número de serie del dispositivo objetivo cuando hay múltiples dispositivos conectados |

## Notas

- Los registros de WebView pueden contener entradas duplicadas si tanto `includeWebViewLogs` como `includeAppLogs` están habilitados.
- `incrementalMode` rastrea la marca de tiempo del último sondeo por paquete en memoria durante la vida útil de la sesión del servidor MCP.
- Use `since` para consultas históricas puntuales; use `incrementalMode` para bucles de sondeo repetidos.

## Ejemplos

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
