# pw_health_check

Verifica el estado de salud y la capacidad de respuesta del WebView y de la página.

## Descripción

Ejecuta una sonda de salud ligera en el WebView que verifica el estado de carga de la página, la presencia de React, la disponibilidad del DOM, el título y la URL. Mide el tiempo de respuesta de ida y vuelta. Útil para diagnosticar si el WebView responde antes de ejecutar otras herramientas `pw_*`.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |
| timeoutMs | number | | 30000 | Tiempo de espera RPC en milisegundos |

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Reporta `pageLoaded`, `hasReact`, `domReady`, `title`, `url` y `lastResponseMs`
- Úselo para diagnosticar por qué las herramientas `pw_*` agotan el tiempo de espera

## Ejemplos

```json
{}
```

```json
{ "packageName": "com.example.app" }
```
