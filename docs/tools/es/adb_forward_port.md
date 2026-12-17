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

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`, `remove`, o `list` |
| localPort | number | (add/remove) | Puerto TCP del lado del host |
| remote | string | (add) | Destino en el dispositivo, p. ej. `tcp:8080` o `localabstract:my_socket` |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

```json
{ "action": "add", "localPort": 8080, "remote": "tcp:8080" }
```

```json
{ "action": "list" }
```

```json
{ "action": "remove", "localPort": 8080 }
```
