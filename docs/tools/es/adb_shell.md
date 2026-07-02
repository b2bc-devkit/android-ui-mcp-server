# adb_shell

Ejecuta un comando shell en el dispositivo Android conectado.

## Descripción

Ejecuta un comando shell arbitrario vía `adb shell` y devuelve su salida. Puede usarse para consultar el estado del dispositivo, gestionar paquetes, inspeccionar el sistema de archivos y más.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| command | string | ✓ | El comando shell a ejecutar |
| serial | string | | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |

## Comandos Comunes

| Comando | Descripción |
|---------|-------------|
| `pm list packages` | Listar todos los paquetes instalados |
| `pm list packages -3` | Listar solo paquetes de terceros |
| `dumpsys battery` | Estado de la batería |
| `getprop ro.build.version.release` | Versión de Android |
| `settings get global airplane_mode_on` | Obtener un ajuste global |
| `input keyevent 26` | Presionar el botón de encendido |

## Ejemplos

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
