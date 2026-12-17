# ui_click_by_text

Hace clic en un elemento de UI nativo coincidiendo con su texto visible.

## Descripción

Busca en la jerarquía de UI actual un elemento cuyo texto o descripción de contenido coincida con la cadena dada, luego hace clic en él. Soporta coincidencia exacta y parcial de texto.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| text | string | ✓ | Texto a coincidir |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
