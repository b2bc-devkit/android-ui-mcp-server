# pw_select_react_component

Selecciona un componente React en el WebView usando un selector react=.

## Descripción

Encuentra y selecciona un componente React en el WebView conectado usando la sintaxis de selector `react=` de Playwright. Devuelve información sobre la instancia del componente, sus props y nodo DOM. Útil como primer paso antes de interactuar con elementos específicos de React.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| query | string | ✓ | — | Consulta de selector React en el formato `react=ComponentName[prop=value]` |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Los nombres de los componentes distinguen entre mayúsculas y minúsculas
- Los filtros de props (`[prop=value]`) son opcionales
- Use `pw_get_react_tree` primero para descubrir los nombres de los componentes

## Ejemplos

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
