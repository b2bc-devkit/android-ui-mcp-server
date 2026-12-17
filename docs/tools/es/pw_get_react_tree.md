# pw_get_react_tree

Obtiene el árbol de componentes React del WebView conectado.

## Descripción

Recorre el árbol de React Fiber a través del motor de automatización Playwright inyectado y devuelve una representación JSON de la jerarquía de componentes. Útil para inspeccionar la estructura, props y estado de los componentes React en aplicaciones Android híbridas o basadas en React.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| maxDepth | number | | — | Profundidad máxima del árbol de componentes a recorrer |
| timeoutMs | number | | 30000 | Tiempo de espera RPC de CDP en milisegundos. Aumentar para árboles grandes o WebViews lentos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere que la aplicación esté usando React en el WebView
- Los árboles grandes pueden tardar más en serializarse — aumente `timeoutMs` en consecuencia
- Use `pw_select_react_component` para luego interactuar con un componente específico

## Ejemplos

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 10, "timeoutMs": 60000 }
```
