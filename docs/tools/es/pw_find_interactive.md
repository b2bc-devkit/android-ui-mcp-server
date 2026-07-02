# pw_find_interactive

Encuentra elementos interactivos con metadatos opcionales de manejadores de React.

## Descripción

Consulta todos los elementos interactivos (botones, entradas, enlaces, objetivos de menú contextual) en el WebView, extrae su ruta CSS, rectángulo delimitador y tipos de manejadores de React, y luego filtra por la categoría solicitada. Útil para descubrir qué se puede hacer clic o recibir foco en un WebView sin inspeccionar manualmente el DOM.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| filter | string | | all | Filtrar el tipo de elemento interactivo: `buttons`, `inputs`, `links`, `context-menu-targets`, o `all` |
| timeoutMs | number | | 30000 | Tiempo de espera RPC CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Reporta metadatos de manejadores de React (p. ej. `onClick`, `onMouseDown`) cuando están disponibles
- Use `filter` para limitar los resultados a un tipo de elemento específico

## Ejemplos

```json
{ "filter": "buttons" }
```

```json
{ "filter": "all", "packageName": "com.example.app" }
```
