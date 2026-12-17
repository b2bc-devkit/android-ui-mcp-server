# ui_set_clipboard

Establecer el contenido del portapapeles de Android a un valor de texto dado.

## Descripción

Escribe el texto dado en el portapapeles del dispositivo. El texto puede luego ser pegado por el usuario o por automatización usando Ctrl+V / `ui_press_key paste`.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
| text | string | ✓ | Texto a escribir en el portapapeles |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

```json
{ "text": "Hello from clipboard!" }
```
