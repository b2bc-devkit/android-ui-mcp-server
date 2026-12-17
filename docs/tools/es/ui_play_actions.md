# ui_play_actions

Reproduce una secuencia previamente grabada de acciones de UI.

## Descripción

Reproduce una lista de acciones de UI (clics, toques, deslizamientos, entrada de texto, pulsaciones de teclas, esperas) en el dispositivo. Las acciones pueden proporcionarse directamente o cargarse desde una sesión de grabación guardada previamente.

Las acciones se reproducen en orden con su sincronización original (con un multiplicador de velocidad opcional).

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| actions | array | (o sessionId) | Array de objetos de acción a reproducir |
| sessionId | string | (o actions) | ID de una sesión previamente grabada para reproducir |
| speedMultiplier | number | | Factor de velocidad de reproducción (p. ej., `2` = 2× más rápido, `0.5` = mitad de velocidad) |
| serial | string | | Número de serie opcional del dispositivo |

## Formato de Acción

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Ejemplos

```json
{
  "sessionId": "session-abc123",
  "speedMultiplier": 1.5
}
```
