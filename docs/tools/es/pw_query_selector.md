# pw_query_selector

Encuentra el primer elemento DOM que coincide con un selector estilo Playwright en el WebView.

## Descripción

Usa el motor de automatización Playwright inyectado para localizar el primer elemento que coincide con el selector. Devuelve las propiedades, atributos y cuadro delimitador del elemento.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
