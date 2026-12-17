# pw_set_value

Establece el valor de un elemento de entrada en el WebView usando un selector estilo Playwright.

## Descripción

Establece directamente la propiedad `.value` de un elemento de entrada a través del motor de automatización Playwright inyectado y despacha los eventos apropiados (`input`, `change`). A diferencia de `pw_fill`, esto es de nivel inferior y puede omitir algunos manejadores de eventos a nivel de framework.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector estilo Playwright |
| value | string | ✓ | — | Valor a establecer en el elemento de entrada |
| timeout | number | | predeterminado del navegador | Tiempo de espera de la operación de Playwright en milisegundos |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Prefiera `pw_fill` para entradas de React/Angular/Vue para activar correctamente la detección de cambios del framework
- Use `pw_set_value` cuando se requiere asignación directa de propiedades

## Ejemplos

```json
{ "selector": "input#quantity", "value": "5" }
```
