# pw_find_interactive

Encuentra elementos interactivos con metadatos opcionales de manejadores de React.

## Descripción

Consulta todos los elementos interactivos (botones, entradas, enlaces, objetivos de menú contextual) en el WebView, extrae su ruta CSS, rectángulo delimitador y tipos de manejadores de React, y luego filtra por la categoría solicitada. Útil para descubrir qué se puede hacer clic o recibir foco en un WebView sin inspeccionar manualmente el DOM.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Reporta metadatos de manejadores de React (p. ej. `onClick`, `onMouseDown`) cuando están disponibles
- Use `filter` para limitar los resultados a un tipo de elemento específico

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
