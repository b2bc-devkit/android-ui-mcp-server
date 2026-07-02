# adb_install

Instala un archivo APK en el dispositivo Android conectado.

## Descripción

Instala el APK dado usando `adb install`. Soporta la reinstalación sobre una versión existente (conservando datos) y la concesión automática de todos los permisos de tiempo de ejecución en el momento de la instalación.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| apkPath | string | ✓ | — | Ruta al archivo APK a instalar |
| reinstall | boolean | | false | Reinstalar si ya está instalado (conserva los datos) |
| grantPermissions | boolean | | false | Conceder todos los permisos de tiempo de ejecución durante la instalación |
| serial | string | | — | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |

## Ejemplos

```json
{ "apkPath": "/path/to/app-debug.apk" }
```

```json
{
  "apkPath": "/path/to/app-debug.apk",
  "reinstall": true,
  "grantPermissions": true
}
```
