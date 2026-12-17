# pw_click

Hace clic en un elemento de un WebView usando un selector estilo Playwright.

## Descripción

Localiza el elemento a través del motor de automatización Playwright inyectado, luego hace clic en él. Soporta todos los tipos de selectores de Playwright incluyendo CSS, XPath, texto y selectores de rol.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión WebView activa (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Use `timeout` para controlar cuánto tiempo espera Playwright a que el elemento sea clickeable
- Use `timeoutMs` para controlar cuánto tiempo esperar a que el script inyectado responda

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
