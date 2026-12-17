# ui_play_actions

Reproduce una secuencia previamente grabada de acciones de UI.

## Descripción

Reproduce una lista de acciones de UI (clics, toques, deslizamientos, entrada de texto, pulsaciones de teclas, esperas) en el dispositivo. Las acciones pueden proporcionarse directamente o cargarse desde una sesión de grabación guardada previamente.

Las acciones se reproducen en orden con su sincronización original (con un multiplicador de velocidad opcional).

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| actions | array<object> | ✓ | Array de objetos de acción a reproducir |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Formato de Acción

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "actions": [
    {
      "type": "click",
      "xpath": "//node[@text='Login']"
    }
  ]
}
```
<!-- TOOL_EXAMPLES_END -->
