# ui_screenshot_element

Tomar una captura de pantalla de un elemento de UI específico.

## Descripción

Captura únicamente el área de la pantalla ocupada por el elemento de UI identificado por el selector XPath dado. Devuelve un PNG codificado en base64 de la región recortada del elemento.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| xpath | string | ✓ | Selector XPath para identificar el elemento |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
