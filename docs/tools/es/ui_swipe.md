# ui_swipe

Realizar un gesto de deslizamiento en la pantalla del dispositivo Android.

## Descripción

Simula un deslizamiento de una coordenada a otra. Puede usarse para desplazarse, deslizar tarjetas, descartar notificaciones y otras interacciones basadas en gestos.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| durationMs | number |  | Duración del deslizamiento en milisegundos (predeterminado: 300) |
| serial | string |  | Número de serie opcional del dispositivo |
| x1 | number | ✓ | Coordenada X inicial en píxeles |
| x2 | number | ✓ | Coordenada X final en píxeles |
| y1 | number | ✓ | Coordenada Y inicial en píxeles |
| y2 | number | ✓ | Coordenada Y final en píxeles |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x1": 540,
  "y1": 1400,
  "x2": 540,
  "y2": 400
}
```
<!-- TOOL_EXAMPLES_END -->
