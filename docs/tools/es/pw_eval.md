# pw_eval

Evalúa una expresión JavaScript en el contexto del WebView conectado.

## Descripción

Ejecuta JavaScript dentro del WebView a través del motor de automatización Playwright inyectado. Los valores de expresión única se pasan tal cual. El código con múltiples sentencias o que contiene declaraciones de variables (`var`/`let`/`const`) o sentencias `return` se envuelve automáticamente en una IIFE (`(function(){...})()`), a menos que la expresión ya comience con una.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| expression | string | ✓ | Expresión JavaScript a evaluar |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- El valor de retorno se serializa a JSON
- Use `pw_inject_script` para scripts más complejos que necesitan `await` en el nivel superior
- El envoltorio automático IIFE maneja la mayoría de los casos de múltiples sentencias automáticamente

## Ejemplos

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
