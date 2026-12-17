# adb_forward_port

Gestiona el reenvío de puertos ADB entre la máquina host y el dispositivo Android.

## Descripción

Reenvía un puerto TCP local en la máquina host a un puerto o socket abstracto en el dispositivo. También soporta reenvío inverso (dispositivo → host) y listar o eliminar reenvíos existentes.

### Acciones

| Acción | Descripción |
|--------|-------------|
| `add` | Reenviar `host tcp:<localPort>` → `dispositivo <remote>` |
| `remove` | Eliminar una regla de reenvío para `localPort` |
| `list` | Listar todos los reenvíos de puerto activos |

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
  "local": "tcp:8080",
  "remote": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
