# adb_reverse_port

Gestiona el reenvío inverso de puertos ADB del dispositivo a la máquina host.

## Descripción

Reenvía inversamente un puerto en el dispositivo Android a un puerto en la máquina host. Esto permite que las aplicaciones que se ejecutan en el dispositivo se conecten a servicios que se ejecutan en la máquina de desarrollo (p. ej., un servidor API local).

### Acciones

| Acción | Descripción |
|--------|-------------|
| `add` | Reenviar `dispositivo tcp:<remotePort>` → `host tcp:<localPort>` |
| `remove` | Eliminar una regla de reenvío inverso |
| `list` | Listar todos los reenvíos inversos activos |

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| local | string | ✓ | Especificación del endpoint local, p. ej. 'tcp:8080' |
| remote | string | ✓ | Destino en el dispositivo, p. ej. `tcp:8080` o `localabstract:my_socket` |
| serial | string | ✓ | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "serial": "emulator-5554",
  "remote": "tcp:8080",
  "local": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
