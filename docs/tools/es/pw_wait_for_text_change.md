# pw_wait_for_text_change

Espera hasta que el texto de un elemento cumpla condiciones contains/notContains.

## Descripción

Sondea el contenido de texto de un elemento en un WebView a intervalos configurables hasta que se cumpla una condición: ya sea hasta que el texto contenga una cadena específica (`containsText`) o hasta que el texto ya no contenga una cadena específica (`notContainsText`). Ambas condiciones pueden combinarse. El sondeo continúa hasta que expire el tiempo de espera.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | | body | Selector de destino del cual observar el texto |
| containsText | string | | — | Esperar hasta que el texto incluya esta cadena |
| notContainsText | string | | — | Esperar hasta que el texto ya no incluya esta cadena |
| timeoutMs | number | sí | — | Tiempo máximo de espera en milisegundos |
| pollIntervalMs | number | | 3000 | Intervalo de sondeo en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Al menos uno de `containsText` o `notContainsText` debe proporcionarse
- Ambas condiciones pueden combinarse — el sondeo se detiene cuando ambas se cumplen
- Devuelve `matched: false` (con `success: true`) si el tiempo de espera expira sin coincidencia

## Ejemplos

```json
{
  "selector": ".status",
  "containsText": "Ready",
  "timeoutMs": 30000
}
```

```json
{
  "selector": "#modal",
  "notContainsText": "Loading",
  "timeoutMs": 60000,
  "pollIntervalMs": 1000
}
```
