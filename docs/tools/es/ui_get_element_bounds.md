# ui_get_element_bounds

Obtiene el cuadro delimitador y las coordenadas centrales de un elemento de UI.

## Descripción

Busca en la jerarquía de UI un elemento que coincida con los criterios dados y devuelve sus límites de pantalla (`left`, `top`, `right`, `bottom`) y coordenadas centrales (`centerX`, `centerY`).

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| xpath | string | ✓ | XPath sin procesar, p. ej. `//node[@text="OK"]` |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
