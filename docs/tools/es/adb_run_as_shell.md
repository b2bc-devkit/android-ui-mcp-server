# adb_run_as_shell

Ejecuta un comando shell en el dispositivo usando `run-as` de Android (contexto UID de la aplicación).

## Descripción

Ejecuta un comando shell como si lo ejecutara la propia aplicación, en su propio contexto UID. Útil para leer archivos privados de la aplicación, acceder al almacenamiento interno de la aplicación o ejecutar binarios incluidos en la aplicación.

> **Nota**: `run-as` solo funciona con aplicaciones depurables. Las versiones de producción o las aplicaciones del sistema pueden rechazarlo.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| command | string | ✓ | Comando shell a ejecutar bajo el contexto run-as |
| package | string | ✓ | Nombre del paquete de Android a ejecutar como, p. ej. `com.example.myapp` |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "command": "ls files"
}
```
<!-- TOOL_EXAMPLES_END -->
