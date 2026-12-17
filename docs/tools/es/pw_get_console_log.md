# pw_get_console_log

Recupera entradas de registro de consola capturadas del WebView conectado.

## Descripción

Devuelve las entradas de registro de consola que han sido capturadas del WebView conectado desde la última conexión o borrado del búfer. Las entradas incluyen nivel de registro, mensaje, marca de tiempo y ubicación de origen cuando está disponible.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| limit | number | | 100 | Número máximo de entradas a devolver (las más recientes) |
| level | string | | — | Filtrar por nivel de registro (`log`, `info`, `warn`, `error`, `debug`). Devuelve todos los niveles si se omite |
| packageName | string | | — | Nombre de paquete opcional (reservado para uso futuro) |

## Notas

- La captura de registros comienza cuando se establece una conexión WebView
- Use `pw_clear_console_log` para restablecer el búfer
- El búfer se borra automáticamente al desconectar

## Ejemplos

```json
{ "limit": 50 }
```

```json
{ "level": "error", "limit": 20 }
```
