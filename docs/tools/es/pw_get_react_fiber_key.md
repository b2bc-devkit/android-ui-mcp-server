# pw_get_react_fiber_key

Descubre automáticamente el prefijo de la clave interna de fiber de React usado en el WebView actual.

## Descripción

React adjunta propiedades internas como `__reactProps$<key>` y `__reactFiber$<key>` a los elementos del DOM, donde `<key>` es una cadena aleatoria que cambia en cada recompilación/reinstalación de la aplicación. Esta herramienta inspecciona el primer hijo de `#root` (o `document.body`) y devuelve:
- `keys`: todas las claves de propiedades internas de React encontradas en el elemento
- `fiberKeyPrefix`: el sufijo aleatorio compartido (p. ej. `abc123def`) que puede usarse con `pw_eval`

Una sola llamada reemplaza el patrón manual de descubrimiento con `pw_eval`.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector estilo Playwright |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- El prefijo de la clave de fiber cambia en cada recompilación/reinstalación — vuelva a ejecutarlo después de reinstalar la aplicación de destino
- Use el `fiberKeyPrefix` devuelto con `pw_eval` para acceder a las estructuras internas de React

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
