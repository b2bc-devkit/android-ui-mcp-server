# pw_select_react_component

Selecciona un componente React en el WebView usando un selector react=.

## Descripción

Encuentra y selecciona un componente React en el WebView conectado usando la sintaxis de selector `react=` de Playwright. Devuelve información sobre la instancia del componente, sus props y nodo DOM. Útil como primer paso antes de interactuar con elementos específicos de React.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector estilo Playwright |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Los nombres de los componentes distinguen entre mayúsculas y minúsculas
- Los filtros de props (`[prop=value]`) son opcionales
- Use `pw_get_react_tree` primero para descubrir los nombres de los componentes

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
