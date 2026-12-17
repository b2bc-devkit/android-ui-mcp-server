# pw_poll_eval

Ejecuta pw_eval repetidamente hasta que se cumpla la condición de parada o se alcance maxIterations.

## Descripción

Evalúa repetidamente una expresión de JavaScript en un WebView hasta que se cumpla una condición de parada o se alcance `maxIterations`. La condición de parada es una expresión booleana de JavaScript evaluada con una variable local `result` de la iteración actual. Útil para esperar cambios de estado asíncronos que no pueden observarse mediante una sola eval.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | Expresión de JavaScript ejecutada en cada iteración |
| intervalMs | number |  | `500` | Retardo entre iteraciones en milisegundos |
| serial | string |  | — | Número de serie opcional del dispositivo |
| timeoutMs | number |  | `5000` | Tiempo de espera RPC por iteración para evaluate |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- La expresión `stopCondition` tiene acceso a una variable local `result` vinculada al valor de la iteración actual
- Use `returnAll: true` para inspeccionar el historial completo de sondeo

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "expression": "document.readyState"
}
```
<!-- TOOL_EXAMPLES_END -->
