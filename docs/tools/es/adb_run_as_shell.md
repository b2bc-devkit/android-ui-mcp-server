# adb_run_as_shell

Ejecuta un comando shell en el dispositivo usando `run-as` de Android (contexto UID de la aplicación).

## Descripción

Ejecuta un comando shell como si lo ejecutara la propia aplicación, en su propio contexto UID. Útil para leer archivos privados de la aplicación, acceder al almacenamiento interno de la aplicación o ejecutar binarios incluidos en la aplicación.

> **Nota**: `run-as` solo funciona con aplicaciones depurables. Las versiones de producción o las aplicaciones del sistema pueden rechazarlo.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Nombre del paquete de Android a ejecutar como, p. ej. `com.example.myapp` |
| command | string | ✓ | Comando shell a ejecutar bajo el contexto run-as |
| serial | string | | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |

## Ejemplos

```json
{
  "packageName": "com.example.myapp",
  "command": "ls /data/user/0/com.example.myapp/files"
}
```

```json
{
  "packageName": "com.example.myapp",
  "command": "cat /data/user/0/com.example.myapp/shared_prefs/settings.xml"
}
```
