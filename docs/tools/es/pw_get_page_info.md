# pw_get_page_info

Obtiene la URL y el título actuales de la página del WebView conectado.

## Descripción

A diferencia de `pw_eval`, esta herramienta NO requiere eval de JavaScript y funciona incluso cuando Content-Security-Policy (CSP) bloquea `unsafe-eval`. Utiliza el comando CDP `Page.getNavigationHistory`, que es una llamada privilegiada de DevTools. También reporta `cspBlocking`, que indica si la página usa un CSP que impediría el funcionamiento de las herramientas `pw_*` basadas en eval.

Útil para:
- Detectar la URL actual en una SPA (aplicación de página única) que usa enrutamiento por hash o por historial
- Obtener el título de la página sin ejecutar JavaScript
- Diagnosticar por qué las herramientas `pw_*` agotan el tiempo de espera (bloqueo por CSP)

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- No ejecuta JavaScript — funciona incluso bajo CSP estricto
- Reporta `url`, `title` y `cspBlocking`

## Ejemplos

```json
{}
```
