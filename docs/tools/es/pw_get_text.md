# pw_get_text

Obtiene el contenido de texto de un elemento en el WebView.

## Descripción

Localiza el elemento a través del motor de automatización Playwright inyectado y devuelve su contenido de texto completo (`element.textContent`), recortado de espacios en blanco al inicio y al final.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector estilo Playwright |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Ejemplos

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
