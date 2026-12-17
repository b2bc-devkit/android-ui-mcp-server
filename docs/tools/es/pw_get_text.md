# pw_get_text

Obtiene el contenido de texto de un elemento en el WebView.

## Descripción

Localiza el elemento a través del motor de automatización Playwright inyectado y devuelve su contenido de texto completo (`element.textContent`), recortado de espacios en blanco al inicio y al final.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector estilo Playwright |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
