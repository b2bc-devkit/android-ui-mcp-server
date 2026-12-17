# pw_dump_react_tree

Alias para el volcado del árbol de React con rootSelector/maxDepth/includeProps opcionales. Devuelve un resumen legible del árbol.

## Descripción

Vuelca el árbol de componentes de React como un resumen de texto legible. Delega en `pw_get_react_tree` y renderiza el resultado con props opcionales. Útil para comprender la jerarquía de componentes de un WebView basado en React sin inspeccionar manualmente los fibers.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| rootSelector | string | | — | Selector raíz opcional (actualmente informativo; el recorrido comienza desde las raíces de React detectadas) |
| maxDepth | number | | 10 | Profundidad máxima del recorrido |
| includeProps | string[] | | — | Lista opcional de nombres de props a incluir en la salida de texto |
| timeoutMs | number | | 30000 | Tiempo de espera RPC CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Use `maxDepth` para limitar la profundidad del recorrido en árboles grandes
- Use `includeProps` para mostrar valores de props específicas en la salida

## Ejemplos

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 20, "includeProps": ["onClick", "disabled"] }
```
