# pw_inject_script

Inyecta y ejecuta JavaScript en el WebView conectado a través de Chrome DevTools Protocol.

## Descripción

Ejecuta código JavaScript arbitrario en el contexto de la página del WebView usando `Runtime.evaluate` de CDP. Soporta `await` para operaciones asíncronas. A diferencia de `pw_eval`, el script se ejecuta directamente sin envoltorio IIFE, dando control total sobre el contexto de ejecución.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| script | string | ✓ | Código JavaScript a ejecutar. Puede usar `await` |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- El script se ejecuta en el contexto de la página del WebView con acceso a `window`, `document`, etc.
- Soporta `await` en el nivel superior (CDP maneja la evaluación asíncrona)
- El valor de retorno se serializa y se devuelve como resultado

## Ejemplos

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
