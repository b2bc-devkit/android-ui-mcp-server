# diag_logs

Lee los registros de diagnóstico internos del servidor MCP — el mismo flujo que se muestra en el panel Diagnóstico de la interfaz de administración.

## Descripción

Devuelve las líneas recientes del búfer circular interno del servidor (se conservan hasta 1000 líneas). Es la salida de ejecución propia del servidor: emparejamiento inalámbrico y descubrimiento mDNS, salud y reinicios del servidor adb, ciclo de vida de la vista previa scrcpy y de UIAutomator2, seguimiento de emuladores, conexiones de clientes MCP y trazado de llamadas de herramientas.

Use esta herramienta para diagnosticar el propio servidor — por qué falló un emparejamiento, si se descubrió un dispositivo, qué ocurrió durante una llamada de herramienta. Para registros **del dispositivo Android** use `adb_logcat` o `adb_app_logs`.

Cada línea es autodescriptiva con la forma `[<marca de tiempo rfc3339>] [<NIVEL>] <mensaje>`, donde el texto del mensaje suele comenzar con una etiqueta de componente entre corchetes como `[ADB]`, `[DAEMON]`, `[SCRCPY]`, `[UIA2]`, `[EMULATOR]`, `[NET]` o `[MCP]`. Algunas líneas de estado (progreso del asistente, ecos de terminal) no tienen prefijo de tiempo/nivel y se tratan como nivel `info` con el componente `other`.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| component | string |  | Filtro de etiqueta de componente canónica (minúsculas, p. ej. `adb`, `daemon`, `scrcpy`, `uia2`, `emulator`, `net`, `diagnostics`; use `other` para líneas sin etiqueta) |
| count | number |  | Número de líneas coincidentes más recientes a devolver (máx. 1000) |
| level | string |  | Severidad mínima: `trace`, `debug`, `info`, `warn` o `error`. `warn` devuelve advertencias y errores; `error` solo errores |
| search | string |  | Filtro de subcadena sin distinción de mayúsculas sobre la línea cruda (p. ej. un número de serie del dispositivo, un endpoint IP, `track-devices`) |
<!-- TOOL_PARAMETERS_END -->

## Campos del resultado

| Campo | Descripción |
|-------|-------------|
| lines | Las líneas de registro coincidentes, de más antigua a más reciente |
| count | Cuántas líneas se devolvieron |
| matched | Total de líneas coincidentes con los filtros antes del truncamiento a `count` |
| bufferLines | Total de líneas retenidas actualmente en el búfer del servidor |
| components | Lista ordenada de las etiquetas de componente presentes en el búfer — ayuda de descubrimiento para el filtro `component` |

## Ejemplos

```json
{ "count": 200, "level": "warn" }
```

```json
{ "component": "adb", "level": "error", "count": 50 }
```

```json
{ "search": "emulator-5554", "count": 100 }
```
