# ui_wait_for_element

Esperar a que aparezca un elemento de UI en la pantalla.

## Descripción

Consulta hasta que el elemento especificado se vuelva visible o se alcance el tiempo de espera. Funciona tanto en modo UIAutomator nativo como en modo DOM de WebView. Útil para esperar después de navegación, carga de contenido o cambios de estado asíncronos.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| timeoutMs | number |  | Tiempo máximo de espera en milisegundos |
| xpath | string | ✓ | Nativo: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:`, o texto plano. Selector CSS cuando `webview: true` |
<!-- TOOL_PARAMETERS_END -->

## Notas

- En modo WebView, debe llamarse primero a `ui_webview connect`
- Devuelve información del elemento (límites, atributos) en caso de éxito
- Devuelve un error si se alcanza el tiempo de espera sin encontrar el elemento

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
