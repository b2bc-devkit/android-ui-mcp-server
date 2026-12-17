# pw_react_set_input

Establece un valor en un input controlado de React usando el setter nativo y dispatchando eventos input/change.

## Descripción

Establece un valor en un input controlado de React usando el setter nativo de valor y dispatchando eventos `input`/`change` para activar las actualizaciones de estado de React. Esto omite el sistema de eventos sintéticos de React y actualiza directamente el valor del input del DOM subyacente, lo cual es necesario para los componentes controlados de React que ignoran las asignaciones programáticas de `value` hechas mediante mutación estándar del DOM.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector CSS para el elemento de entrada de destino |
| serial | string |  | Número de serie opcional del dispositivo |
| value | string | ✓ | Valor a establecer en el input |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Usa el setter nativo de valor para omitir la protección de input controlado de React
- Dispatcha eventos `input` y `change` por defecto para activar las actualizaciones de estado de React
- Use `events` para personalizar qué eventos se dispatchan después de establecer el valor

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "input[name='email']",
  "value": "user@example.com"
}
```
<!-- TOOL_EXAMPLES_END -->
