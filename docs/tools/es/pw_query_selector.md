# pw_query_selector

Encuentra el primer elemento DOM que coincide con un selector estilo Playwright en el WebView.

## Descripción

Usa el motor de automatización Playwright inyectado para localizar el primer elemento que coincide con el selector. Devuelve las propiedades, atributos y cuadro delimitador del elemento.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Ejemplos

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
