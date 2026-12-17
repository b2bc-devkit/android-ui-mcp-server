# pw_query_selector_all

Encuentra todos los elementos DOM que coinciden con un selector estilo Playwright en el WebView.

## Descripción

Usa el motor de automatización Playwright inyectado para localizar todos los elementos que coinciden con el selector. Devuelve una lista de elementos con sus propiedades, atributos y cuadros delimitadores.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Ejemplos

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
