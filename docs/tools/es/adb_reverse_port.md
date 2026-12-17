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

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`, `remove`, o `list` |
| remotePort | number | (add/remove) | Puerto TCP del lado del dispositivo |
| localPort | number | (add) | Puerto TCP del lado del host al que reenviar |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

```json
{ "action": "add", "remotePort": 3000, "localPort": 3000 }
```

```json
{ "action": "list" }
```
