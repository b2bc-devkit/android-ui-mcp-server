# ui_swipe

Realizar un gesto de deslizamiento en la pantalla del dispositivo Android.

## Descripción

Simula un deslizamiento de una coordenada a otra. Puede usarse para desplazarse, deslizar tarjetas, descartar notificaciones y otras interacciones basadas en gestos.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| startX | number | ✓ | Coordenada X inicial en píxeles |
| startY | number | ✓ | Coordenada Y inicial en píxeles |
| endX | number | ✓ | Coordenada X final en píxeles |
| endY | number | ✓ | Coordenada Y final en píxeles |
| duration | number | | Duración del deslizamiento en milisegundos (predeterminado: 300) |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

Deslizar hacia arriba (desplazar hacia abajo):
```json
{ "startX": 540, "startY": 1400, "endX": 540, "endY": 400 }
```

Deslizar hacia la derecha (volver):
```json
{ "startX": 50, "startY": 960, "endX": 900, "endY": 960, "duration": 200 }
```
