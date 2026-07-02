# pw_scroll

Desplaza un elemento o la página por un delta relativo usando element.scrollBy().

## Descripción

Utiliza `scrollBy()` de JavaScript para desplazarse dentro de un WebView. A diferencia de `ui_swipe`, que emplea gestos táctiles nativos mediante ADB, esta herramienta funciona incluso cuando `touch-action` o `pointer-events` de CSS bloquean los gestos nativos de desplazamiento hacia el contenido del WebView. Si no se proporciona un selector, desplaza el elemento de scroll del documento (desplazamiento a nivel de página).

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Selector CSS/Playwright del elemento desplazable (opcional — por defecto la página) |
| deltaX | number | | 0 | Delta de desplazamiento horizontal en píxeles (positivo = derecha) |
| deltaY | number | | 0 | Delta de desplazamiento vertical en píxeles (positivo = abajo) |
| timeoutMs | number | | 30000 | Tiempo de espera RPC CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Funciona incluso cuando `touch-action` o `pointer-events` de CSS bloquean los gestos táctiles nativos
- Use valores positivos para desplazar abajo/derecha, negativos para arriba/izquierda
- Sin `selector`, desplaza toda la página

## Ejemplos

```json
{ "deltaY": 300 }
```

```json
{ "selector": ".scroll-container", "deltaY": 500 }
```

```json
{ "deltaY": -200 }
```
