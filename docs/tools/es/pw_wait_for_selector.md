# pw_wait_for_selector

Espera a que aparezca en el WebView un elemento que coincida con un selector estilo Playwright.

## Descripción

Usa el motor de automatización Playwright inyectado para sondear hasta que el elemento especificado esté en el estado deseado (`attached` o `visible`). Lanza una excepción si se alcanza el tiempo de espera.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector estilo Playwright |
| timeout | number | | predeterminado del navegador | Tiempo de espera de la operación de Playwright en milisegundos |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos. Aumentar cuando el WebView o la página tardan en responder |
| state | string | | — | `attached` o `visible`. El predeterminado es el de Playwright (`visible`) |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- `attached` — el elemento existe en el DOM (puede estar oculto)
- `visible` — el elemento es visible en el viewport

## Ejemplos

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
