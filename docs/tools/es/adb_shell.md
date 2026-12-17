# adb_shell

Ejecuta un comando shell en el dispositivo Android conectado.

## Descripción

Ejecuta un comando shell arbitrario vía `adb shell` y devuelve su salida. Puede usarse para consultar el estado del dispositivo, gestionar paquetes, inspeccionar el sistema de archivos y más.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| command | string | ✓ | El comando shell a ejecutar |
| runAs | string |  | Nombre de paquete opcional para ejecutar el comando en el contexto `run-as <package>` |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
| timeoutMs | number |  | Indicación de tiempo de espera opcional en milisegundos |
<!-- TOOL_PARAMETERS_END -->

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
