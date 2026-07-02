# pw_press

Presiona una tecla del teclado en el contexto de un elemento seleccionado en el WebView.

## Descripción

Localiza el elemento a través del motor de automatización Playwright inyectado y presiona la tecla de teclado especificada. Útil para enviar formularios (Enter), alternar casillas de verificación (Space) o activar atajos de teclado.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector estilo Playwright para el elemento objetivo |
| key | string | ✓ | — | Tecla de teclado a presionar (p. ej. `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| timeout | number | | predeterminado del navegador | Tiempo de espera de la operación de Playwright en milisegundos |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Ejemplos

```json
{ "selector": "input[type='text']", "key": "Enter" }
```

```json
{ "selector": "#search", "key": "Escape" }
```
