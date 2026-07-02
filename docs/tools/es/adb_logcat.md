# adb_logcat

Ver registros sin procesar del dispositivo Android conectado.

## Descripción

Recupera la salida reciente de logcat, opcionalmente filtrada por nivel de registro, nombre de paquete o una especificación de filtro de logcat. Cuando se proporciona `packageName` y `strict` es `true`, solo se devuelven los registros del PID de esa aplicación.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| lines | number | | 100 | Número de líneas de registro recientes a recuperar |
| filter | string | | — | Especificación de filtro de logcat, p. ej. `*:E` para solo errores, `MyTag:D *:S` para una etiqueta específica |
| packageName | string | | — | Filtrar registros para un paquete de aplicación específico |
| strict | boolean | | false | Cuando es `true` y `packageName` está establecido, filtra exclusivamente por el PID de la aplicación |
| serial | string | | — | Número de serie opcional del dispositivo |

## Ejemplos de Filtros

| Filtro | Significado |
|--------|---------|
| `*:E` | Solo nivel de error y superior de cualquier etiqueta |
| `MyTag:D *:S` | Debug de `MyTag`, silenciar todo lo demás |
| `ActivityManager:I *:S` | Info solo de ActivityManager |

## Ejemplos

```json
{ "lines": 200, "filter": "*:E" }
```

```json
{
  "packageName": "com.example.app",
  "strict": true,
  "lines": 500
}
```
