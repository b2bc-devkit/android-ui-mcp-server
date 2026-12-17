# pw_clear_console_log

Borra el búfer de registros de consola capturados para el WebView conectado.

## Descripción

Restablece el búfer de registros de consola en memoria que acumula entradas del WebView conectado. Después de borrar, `pw_get_console_log` solo devolverá entradas registradas después de esta llamada.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | Nombre de paquete opcional (reservado para uso futuro) |

## Ejemplos

```json
{}
```
