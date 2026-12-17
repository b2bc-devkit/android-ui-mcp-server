# adb_logcat

Ver registros sin procesar del dispositivo Android conectado.

## Descripción

Recupera la salida reciente de logcat, opcionalmente filtrada por nivel de registro, nombre de paquete o una especificación de filtro de logcat. Cuando se proporciona `packageName` y `strict` es `true`, solo se devuelven los registros del PID de esa aplicación.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| count | number |  | Número de líneas de registro recientes a recuperar |
| filter | string |  | Especificación de filtro de logcat, p. ej. `*:E` para solo errores, `MyTag:D *:S` para una etiqueta específica |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos de Filtros

| Filtro | Significado |
|--------|---------|
| `*:E` | Solo nivel de error y superior de cualquier etiqueta |
| `MyTag:D *:S` | Debug de `MyTag`, silenciar todo lo demás |
| `ActivityManager:I *:S` | Info solo de ActivityManager |

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "count": 100,
  "filter": "*:E"
}
```
<!-- TOOL_EXAMPLES_END -->
