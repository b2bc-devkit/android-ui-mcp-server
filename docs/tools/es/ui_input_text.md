# ui_input_text

Escribe texto en el campo de entrada actualmente enfocado o seleccionado.

## Descripción

Envía entrada de texto al dispositivo. Puede dirigirse a un elemento específico por selector, o escribir en el campo actualmente enfocado si no se proporciona selector.

Soporta entrada nativa de Android y entrada DOM de WebView. En modo WebView, establece el atributo value y despacha eventos input/change.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| text | string | ✓ | Texto a escribir |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
