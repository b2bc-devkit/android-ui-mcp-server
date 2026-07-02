# pw_fill

Rellena un elemento de entrada con un valor usando un selector estilo Playwright.

## Descripción

Localiza un elemento input/textarea en el WebView conectado a través del motor de automatización Playwright inyectado, lo borra y escribe el valor especificado.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selector estilo Playwright dirigido al elemento de entrada |
| value | string | ✓ | — | Valor a rellenar en la entrada |
| timeout | number | | predeterminado del navegador | Tiempo de espera de la operación de Playwright en milisegundos |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos. Aumentar cuando el WebView o la página tardan en responder |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Borra el valor existente antes de rellenar
- Use `pw_press` con `Enter` después de rellenar para enviar formularios

## Ejemplos

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
