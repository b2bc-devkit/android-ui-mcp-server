# pw_wait_for_react_update

Espera a que ocurra una actualización de React Fiber en el WebView conectado.

## Descripción

Escucha eventos de commit de React Fiber a través del motor de automatización inyectado. Se resuelve cuando se completa un ciclo de actualización de estado/props de React. Útil para sincronizar la automatización con cambios de estado asíncronos de React.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector de destino del cual observar el texto |
| serial | string |  | — | Número de serie opcional del dispositivo |
| timeoutMs | number |  | `5000` | Tiempo de espera RPC de CDP en milisegundos. Debe ser mayor que `timeout` |
<!-- TOOL_PARAMETERS_END -->

## Notas

- `timeoutMs` siempre debe ser mayor que `timeout` para evitar el tiempo de espera de CDP antes del de Playwright
- Útil después de activar acciones que causan cambios de estado asíncronos de React (p. ej., clics de botón, llamadas API)

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
