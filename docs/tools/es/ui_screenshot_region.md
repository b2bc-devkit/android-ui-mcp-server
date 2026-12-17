# ui_screenshot_region

Capturar una captura de pantalla de una región específica de la pantalla.

## Descripción

Toma una captura de pantalla de la pantalla completa y la recorta a la región de píxeles especificada. Devuelve un PNG codificado en base64. Útil para capturar áreas específicas sin necesidad de un selector de elemento de UI.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| height | number | ✓ | Alto de la región en píxeles |
| serial | string |  | Número de serie opcional del dispositivo |
| width | number | ✓ | Ancho de la región en píxeles |
| x | number | ✓ | Borde izquierdo de la región en píxeles |
| y | number | ✓ | Borde superior de la región en píxeles |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
