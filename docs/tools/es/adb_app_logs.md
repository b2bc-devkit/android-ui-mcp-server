# adb_app_logs

Obtener logs completos y categorizados de una aplicación Android.

## Descripción

Obtiene logs de múltiples fuentes y los organiza en categorías: logs de aplicación Java/Kotlin, logs de consola JavaScript de WebView/React Native/Capacitor, logs nativos NDK C/C++, logs del sistema (ActivityManager, PackageManager) y logs de fallos (FATAL EXCEPTIONS, ANR, fallos nativos).

Soporta polling incremental (`incrementalMode`) para obtener solo logs desde la última llamada – útil para monitorización continua sin duplicados.

El filtrado de logs utiliza `adb logcat` con filtrado basado en PID derivado del nombre del paquete, asegurando que solo se devuelvan logs de la aplicación objetivo.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|-----------|----------------|-------------|
| packageName | string | ✓ | — | Nombre del paquete de la aplicación, p. ej. `com.example.myapp` |
| lines | number | | 200 | Máx. líneas de log por categoría |
| logLevel | string | | `DEBUG` | Nivel mínimo: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Incluir logs de aplicación Java/Kotlin |
| includeWebViewLogs | boolean | | true | Incluir logs de consola JS de WebView/React Native |
| includeNativeLogs | boolean | | true | Incluir logs nativos C/C++ NDK |
| includeSystemLogs | boolean | | true | Incluir logs del sistema relacionados con la app |
| includeCrashLogs | boolean | | true | Incluir logs de fallos y trazas de pila |
| since | string | | — | Devolver solo logs desde esta marca de tiempo (p. ej. `"MM-DD HH:MM:SS.mmm"` o relativo `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Devolver solo logs desde la última llamada para este paquete |
| clearBuffer | boolean | | false | Limpiar el búfer logcat antes de leer |
| serial | string | | — | Número de serie del dispositivo objetivo cuando hay varios conectados |

## Notas

- Los logs de WebView pueden contener entradas duplicadas si tanto `includeWebViewLogs` como `includeAppLogs` están habilitados.
- `incrementalMode` rastrea el último timestamp de sondeo por paquete en memoria durante la sesión del servidor MCP.
- Usa `since` para consultas históricas únicas; usa `incrementalMode` para bucles de polling repetidos.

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
