# pw_wait_for_selector

Espera a que aparezca en el WebView un elemento que coincida con un selector estilo Playwright.

## Descripción

Usa el motor de automatización Playwright inyectado para sondear hasta que el elemento especificado esté en el estado deseado (`attached` o `visible`). Lanza una excepción si se alcanza el tiempo de espera.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector estilo Playwright |
| serial | string |  | — | Número de serie opcional del dispositivo |
| timeoutMs | number |  | `5000` | Tiempo de espera RPC de CDP en milisegundos. Aumentar cuando el WebView o la página tardan en responder |
<!-- TOOL_PARAMETERS_END -->

## Notas

- `attached` — el elemento existe en el DOM (puede estar oculto)
- `visible` — el elemento es visible en el viewport

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
