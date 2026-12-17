# ui_set_clipboard

Establecer el contenido del portapapeles de Android a un valor de texto dado.

## Descripción

Escribe el texto dado en el portapapeles del dispositivo. El texto puede luego ser pegado por el usuario o por automatización usando Ctrl+V / `ui_press_key paste`.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| text | string | ✓ | Texto a escribir en el portapapeles |
| serial | string | | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |

## Ejemplos

```json
{ "text": "Hello from clipboard!" }
```
