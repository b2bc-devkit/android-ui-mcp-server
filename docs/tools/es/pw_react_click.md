# pw_react_click

Hace clic en un componente de React resolviendo su árbol de fiber e invocando el manejador directamente desde memoizedProps.

## Descripción

A diferencia de `pw_click`, esta herramienta SOLO usa la ruta del fiber de React — no se dispatchan eventos del DOM. Es el enfoque recomendado para aplicaciones React 18+ donde el dispatch de `MouseEvent` sintético no se propaga a través de la delegación de eventos de React en el contenedor raíz.

La herramienta recorre el árbol de fiber hacia arriba desde el elemento del DOM coincidente para encontrar el manejador más cercano en `memoizedProps` y lo invoca con un objeto de evento sintético.

Permite encontrar elementos por selector CSS (`selector`) o por contenido de texto visible (`textContent`). Use `eventType` para disparar `onClick` (por defecto), `onContextMenu` u `onMouseDown`. Use `maxFiberDepth` para controlar la profundidad del recorrido del árbol de fiber (por defecto: 15).

Devuelve `success`, `foundAt` (profundidad del fiber), `elementTag` y `handlerName`.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector CSS para encontrar el elemento de destino. Se requiere `selector` o `textContent` |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- No se dispatchan eventos del DOM — solo se invoca directamente el manejador de React
- Preferido sobre `pw_click` para aplicaciones React 18+
- Use `textContent` cuando el objetivo carece de un selector CSS estable

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
