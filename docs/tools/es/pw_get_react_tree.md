# pw_get_react_tree

Obtiene el árbol de componentes React del WebView conectado.

## Descripción

Recorre el árbol de React Fiber a través del motor de automatización Playwright inyectado y devuelve una representación JSON de la jerarquía de componentes. Útil para inspeccionar la estructura, props y estado de los componentes React en aplicaciones Android híbridas o basadas en React.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector CSS del elemento a inspeccionar |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere que la aplicación esté usando React en el WebView
- Los árboles grandes pueden tardar más en serializarse — aumente `timeoutMs` en consecuencia
- Use `pw_select_react_component` para luego interactuar con un componente específico

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
