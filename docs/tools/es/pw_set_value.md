# pw_set_value

Establece el valor de un elemento de entrada en el WebView usando un selector estilo Playwright.

## Descripción

Establece directamente la propiedad `.value` de un elemento de entrada a través del motor de automatización Playwright inyectado y despacha los eventos apropiados (`input`, `change`). A diferencia de `pw_fill`, esto es de nivel inferior y puede omitir algunos manejadores de eventos a nivel de framework.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector estilo Playwright |
| serial | string |  | Número de serie opcional del dispositivo |
| value | string | ✓ | Valor a establecer en el elemento de entrada |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Prefiera `pw_fill` para entradas de React/Angular/Vue para activar correctamente la detección de cambios del framework
- Use `pw_set_value` cuando se requiere asignación directa de propiedades

## Ejemplos

```json
{ "selector": "input#quantity", "value": "5" }
```
