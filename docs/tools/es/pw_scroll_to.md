# pw_scroll_to

Desplaza un elemento (o la página) a una posición absoluta usando element.scrollTo().

## Descripción

Establece la posición de desplazamiento en coordenadas x/y exactas. Si no se proporciona un selector, desplaza el elemento de scroll del documento (desplazamiento a nivel de página). Utiliza el motor de automatización de Playwright inyectado en el WebView.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Selector CSS/Playwright del elemento desplazable (opcional — por defecto la página) |
| x | number | | 0 | Posición absoluta de desplazamiento horizontal en píxeles |
| y | number | | 0 | Posición absoluta de desplazamiento vertical en píxeles |
| timeoutMs | number | | 30000 | Tiempo de espera RPC CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Establece una posición absoluta (a diferencia de `pw_scroll`, que usa un delta relativo)
- Use `x: 0, y: 0` para volver al inicio

## Ejemplos

```json
{ "x": 0, "y": 0 }
```

```json
{ "selector": ".scroll-container", "x": 0, "y": 500 }
```
