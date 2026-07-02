# pw_click

Hace clic en un elemento de un WebView usando un selector estilo Playwright.

## Descripción

Localiza el elemento a través del motor de automatización Playwright inyectado, luego hace clic en él. Soporta todos los tipos de selectores de Playwright incluyendo CSS, XPath, texto y selectores de rol.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| timeout | number | | predeterminado del navegador | Tiempo de espera de la operación de Playwright en milisegundos |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos. Aumentar cuando el WebView o la página tardan en responder |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere una conexión WebView activa (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Use `timeout` para controlar cuánto tiempo espera Playwright a que el elemento sea clickeable
- Use `timeoutMs` para controlar cuánto tiempo esperar a que el script inyectado responda

## Ejemplos

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
