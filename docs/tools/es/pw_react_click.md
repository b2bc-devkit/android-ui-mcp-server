# pw_react_click

Hace clic en un componente de React resolviendo su árbol de fiber e invocando el manejador directamente desde memoizedProps.

## Descripción

A diferencia de `pw_click`, esta herramienta SOLO usa la ruta del fiber de React — no se dispatchan eventos del DOM. Es el enfoque recomendado para aplicaciones React 18+ donde el dispatch de `MouseEvent` sintético no se propaga a través de la delegación de eventos de React en el contenedor raíz.

La herramienta recorre el árbol de fiber hacia arriba desde el elemento del DOM coincidente para encontrar el manejador más cercano en `memoizedProps` y lo invoca con un objeto de evento sintético.

Permite encontrar elementos por selector CSS (`selector`) o por contenido de texto visible (`textContent`). Use `eventType` para disparar `onClick` (por defecto), `onContextMenu` u `onMouseDown`. Use `maxFiberDepth` para controlar la profundidad del recorrido del árbol de fiber (por defecto: 15).

Devuelve `success`, `foundAt` (profundidad del fiber), `elementTag` y `handlerName`.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Selector CSS para encontrar el elemento de destino. Se requiere `selector` o `textContent` |
| textContent | string | | — | Encuentra el elemento más específico cuyo textContent contiene esta cadena. Preferido sobre `selector` para componentes de React que carecen de clases CSS estables |
| eventType | string | | click | Qué manejador de eventos de React invocar: `click` (onClick), `contextmenu` (onContextMenu), o `mousedown` (onMouseDown) |
| maxFiberDepth | number | | 15 | Cuántos niveles hacia arriba en el árbol de fiber de React buscar el manejador |
| payload | object | | — | Propiedades adicionales del evento sintético a combinar (p. ej. `{ clientX: 100, clientY: 200 }`) |
| timeout | number | | 30000 | Tiempo de espera en milisegundos para la visibilidad del elemento al usar `selector` |
| timeoutMs | number | | 30000 | Tiempo de espera RPC CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- No se dispatchan eventos del DOM — solo se invoca directamente el manejador de React
- Preferido sobre `pw_click` para aplicaciones React 18+
- Use `textContent` cuando el objetivo carece de un selector CSS estable

## Ejemplos

```json
{ "selector": "#submit" }
```

```json
{ "textContent": "Submit", "eventType": "click" }
```

```json
{ "textContent": "Menu", "eventType": "contextmenu" }
```
