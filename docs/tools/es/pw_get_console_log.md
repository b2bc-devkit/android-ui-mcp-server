# pw_get_console_log

Recupera entradas de registro de consola capturadas del WebView conectado.

## Descripción

Devuelve las entradas de registro de consola que han sido capturadas del WebView conectado desde la última conexión o borrado del búfer. Las entradas incluyen nivel de registro, mensaje, marca de tiempo y ubicación de origen cuando está disponible.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- La captura de registros comienza cuando se establece una conexión WebView
- Use `pw_clear_console_log` para restablecer el búfer
- El búfer se borra automáticamente al desconectar

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
