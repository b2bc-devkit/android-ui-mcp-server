# pw_poll_eval

Ejecuta pw_eval repetidamente hasta que se cumpla la condición de parada o se alcance maxIterations.

## Descripción

Evalúa repetidamente una expresión de JavaScript en un WebView hasta que se cumpla una condición de parada o se alcance `maxIterations`. La condición de parada es una expresión booleana de JavaScript evaluada con una variable local `result` de la iteración actual. Útil para esperar cambios de estado asíncronos que no pueden observarse mediante una sola eval.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| expression | string | sí | — | Expresión de JavaScript ejecutada en cada iteración |
| stopCondition | string | sí | — | Expresión booleana de JavaScript evaluada con la variable local `result` de la iteración actual |
| maxIterations | number | sí | — | Número máximo de iteraciones de sondeo |
| intervalMs | number | sí | — | Retardo entre iteraciones en milisegundos |
| returnAll | boolean | | false | Cuando es true, devuelve todos los resultados de las iteraciones; de lo contrario, solo el último |
| timeoutMs | number | | 30000 | Tiempo de espera RPC por iteración para evaluate |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- La expresión `stopCondition` tiene acceso a una variable local `result` vinculada al valor de la iteración actual
- Use `returnAll: true` para inspeccionar el historial completo de sondeo

## Ejemplos

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
