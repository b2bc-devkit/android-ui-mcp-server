# pw_fill

Rellena un elemento de entrada con un valor usando un selector estilo Playwright.

## Descripción

Localiza un elemento input/textarea en el WebView conectado a través del motor de automatización Playwright inyectado, lo borra y escribe el valor especificado.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector estilo Playwright dirigido al elemento de entrada |
| serial | string |  | Número de serie opcional del dispositivo |
| value | string | ✓ | Valor a rellenar en la entrada |
<!-- TOOL_PARAMETERS_END -->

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
