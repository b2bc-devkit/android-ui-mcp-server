# ui_highlight_element

Resalta visualmente un elemento de UI en la pantalla del dispositivo.

## Descripción

Dibuja una superposición o borde de color en un elemento de UI identificado por XPath. Útil para depuración con capturas de pantalla — tome una captura de pantalla después de resaltar para confirmar visualmente qué elemento fue objetivo.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| xpath | string | ✓ | Selector XPath que identifica el elemento a resaltar |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
