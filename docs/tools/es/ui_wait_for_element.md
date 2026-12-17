# ui_wait_for_element

Esperar a que aparezca un elemento de UI en la pantalla.

## Descripción

Consulta hasta que el elemento especificado se vuelva visible o se alcance el tiempo de espera. Funciona tanto en modo UIAutomator nativo como en modo DOM de WebView. Útil para esperar después de navegación, carga de contenido o cambios de estado asíncronos.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Nativo: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:`, o texto plano. Selector CSS cuando `webview: true` |
| timeoutMs | number | | 10000 | Tiempo máximo de espera en milisegundos |
| webview | boolean | | false | Si es `true`, espera un selector CSS en el DOM del WebView conectado |
| serial | string | | — | Número de serie opcional del dispositivo |

## Notas

- En modo WebView, debe llamarse primero a `ui_webview connect`
- Devuelve información del elemento (límites, atributos) en caso de éxito
- Devuelve un error si se alcanza el tiempo de espera sin encontrar el elemento

## Ejemplos

```json
{ "selector": "@id:loadingSpinner", "timeoutMs": 15000 }
```

```json
{ "selector": ".dashboard-content", "webview": true, "timeoutMs": 10000 }
```
