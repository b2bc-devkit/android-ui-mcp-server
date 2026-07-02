# adb_uninstall

Desinstala una aplicación del dispositivo Android conectado.

## Descripción

Elimina la aplicación especificada del dispositivo usando `adb uninstall`. Opcionalmente conserva los directorios de datos y caché de la aplicación después de la desinstalación.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Nombre del paquete de la aplicación a desinstalar, p. ej. `com.example.app` |
| keepData | boolean | | false | Conservar los directorios de datos y caché de la aplicación después de la desinstalación |
| serial | string | | — | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |

## Ejemplos

```json
{ "packageName": "com.example.app" }
```

```json
{ "packageName": "com.example.app", "keepData": true }
```
