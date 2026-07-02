# adb_wifi_connect

Conecta a un dispositivo Android vía ADB WiFi.

## Descripción

Establece una conexión ADB a un dispositivo a través de la red. El dispositivo debe tener **Depuración inalámbrica** (Android 11+) o **ADB over WiFi** habilitado en Opciones de desarrollador.

Se puede usar `ip` o `host` indistintamente.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| ip | string | (o host) | — | Dirección IP del dispositivo, p. ej. `192.168.1.100`. Puede incluir puerto: `192.168.1.100:5555`. Alias de `host`. |
| host | string | (o ip) | — | Nombre de host o dirección IP del dispositivo. Alias de `ip`. |
| port | number | | 5555 | Puerto ADB en el dispositivo |

## Ejemplos

```json
{ "ip": "192.168.1.100" }
```

```json
{ "host": "192.168.1.100", "port": 5555 }
```
