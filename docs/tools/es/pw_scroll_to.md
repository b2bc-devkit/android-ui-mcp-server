# pw_scroll_to

Desplaza un elemento (o la página) a una posición absoluta usando element.scrollTo().

## Descripción

Establece la posición de desplazamiento en coordenadas x/y exactas. Si no se proporciona un selector, desplaza el elemento de scroll del documento (desplazamiento a nivel de página). Utiliza el motor de automatización de Playwright inyectado en el WebView.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| x | number | ✓ | Posición absoluta de desplazamiento horizontal en píxeles |
| y | number | ✓ | Posición absoluta de desplazamiento vertical en píxeles |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Establece una posición absoluta (a diferencia de `pw_scroll`, que usa un delta relativo)
- Use `x: 0, y: 0` para volver al inicio

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 100,
  "y": 200
}
```
<!-- TOOL_EXAMPLES_END -->
