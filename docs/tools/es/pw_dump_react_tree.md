# pw_dump_react_tree

Alias para el volcado del árbol de React con rootSelector/maxDepth/includeProps opcionales. Devuelve un resumen legible del árbol.

## Descripción

Vuelca el árbol de componentes de React como un resumen de texto legible. Delega en `pw_get_react_tree` y renderiza el resultado con props opcionales. Útil para comprender la jerarquía de componentes de un WebView basado en React sin inspeccionar manualmente los fibers.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string |  | Selector CSS del elemento raíz (opcional — por defecto el body del documento) |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Use `maxDepth` para limitar la profundidad del recorrido en árboles grandes
- Use `includeProps` para mostrar valores de props específicas en la salida

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
