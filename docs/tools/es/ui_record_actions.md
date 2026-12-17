# ui_record_actions

Iniciar o detener la grabación de eventos de interacción de UI en el dispositivo.

## Descripción

Inicia una sesión de grabación que captura las interacciones de UI iniciadas por el usuario (toques, deslizamientos, pulsaciones de teclas, entrada de texto) desde el flujo de eventos del dispositivo. La grabación puede luego reproducirse con `ui_play_actions`.

Las interacciones físicas se capturan mediante `getevent`, por lo que los eventos iniciados por herramientas ADB durante la grabación también se capturan.

### Acciones

| Acción | Descripción |
|--------|-------------|
| `start` | Iniciar una nueva sesión de grabación |
| `stop` | Finalizar la sesión de grabación activa y devolver las acciones grabadas |
| `status` | Comprobar si hay una grabación activa actualmente |

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| action | string | ✓ | `start`, `stop` o `status` |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

Iniciar grabación:
```json
{ "action": "start" }
```

Detener y recuperar las acciones:
```json
{ "action": "stop" }
```
