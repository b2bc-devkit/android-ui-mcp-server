# pw_scroll

Desplaza un elemento o la página por un delta relativo usando element.scrollBy().

## Descripción

Utiliza `scrollBy()` de JavaScript para desplazarse dentro de un WebView. A diferencia de `ui_swipe`, que emplea gestos táctiles nativos mediante ADB, esta herramienta funciona incluso cuando `touch-action` o `pointer-events` de CSS bloquean los gestos nativos de desplazamiento hacia el contenido del WebView. Si no se proporciona un selector, desplaza el elemento de scroll del documento (desplazamiento a nivel de página).

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Número de serie opcional del dispositivo |
| x | number |  | `0` | Desplazamiento horizontal de scroll (0 por defecto) |
| y | number |  | `0` | Desplazamiento vertical de scroll (0 por defecto) |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Funciona incluso cuando `touch-action` o `pointer-events` de CSS bloquean los gestos táctiles nativos
- Use valores positivos para desplazar abajo/derecha, negativos para arriba/izquierda
- Sin `selector`, desplaza toda la página

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 0,
  "y": 300
}
```
<!-- TOOL_EXAMPLES_END -->
