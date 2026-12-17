# pw_wait_for_react_update

Espera a que ocurra una actualización de React Fiber en el WebView conectado.

## Descripción

Escucha eventos de commit de React Fiber a través del motor de automatización inyectado. Se resuelve cuando se completa un ciclo de actualización de estado/props de React. Útil para sincronizar la automatización con cambios de estado asíncronos de React.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| timeout | number | | — | Tiempo máximo en milisegundos para esperar una actualización de React Fiber (lado Playwright) |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos. Debe ser mayor que `timeout` |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- `timeoutMs` siempre debe ser mayor que `timeout` para evitar el tiempo de espera de CDP antes del de Playwright
- Útil después de activar acciones que causan cambios de estado asíncronos de React (p. ej., clics de botón, llamadas API)

## Ejemplos

```json
{ "timeout": 5000, "timeoutMs": 10000 }
```
