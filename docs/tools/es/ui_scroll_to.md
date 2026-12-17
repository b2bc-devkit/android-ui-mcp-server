# ui_scroll_to

Desplazar la pantalla o un contenedor desplazable para traer un elemento a la vista.

## Descripción

Se desplaza en la dirección especificada hasta que el elemento objetivo es visible, o se desplaza a un elemento específico identificado por un selector. Admite contenedores desplazables de UI nativa.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| xpath | string | ✓ | Selector XPath del elemento objetivo al que desplazarse |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
