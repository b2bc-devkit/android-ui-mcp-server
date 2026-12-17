# pw_query_selector_all

Encuentra todos los elementos DOM que coinciden con un selector estilo Playwright en el WebView.

## Descripción

Usa el motor de automatización Playwright inyectado para localizar todos los elementos que coinciden con el selector. Devuelve una lista de elementos con sus propiedades, atributos y cuadros delimitadores.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
