# pw_press

Presiona una tecla del teclado en el contexto de un elemento seleccionado en el WebView.

## Descripción

Localiza el elemento a través del motor de automatización Playwright inyectado y presiona la tecla de teclado especificada. Útil para enviar formularios (Enter), alternar casillas de verificación (Space) o activar atajos de teclado.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| key | string | ✓ | Tecla de teclado a presionar (p. ej. `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "key": "Enter"
}
```
<!-- TOOL_EXAMPLES_END -->
