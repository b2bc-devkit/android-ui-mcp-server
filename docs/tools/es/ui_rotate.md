# ui_rotate

Rotar la pantalla del dispositivo.

## Descripción

Establece la orientación de la pantalla en modo vertical, horizontal o rotación automática.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| orientation | string | ✓ | `portrait`, `landscape`, `portrait_reverse`, `landscape_reverse` o `auto` |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
