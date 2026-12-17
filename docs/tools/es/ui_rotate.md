# ui_rotate

Rotar la pantalla del dispositivo.

## Descripción

Establece la orientación de la pantalla en modo vertical, horizontal o rotación automática.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| direction | string | ✓ | Dirección de rotación objetivo. Valores permitidos: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
