# ui_input_text

Escribe texto en el campo de entrada actualmente enfocado o seleccionado.

## Descripción

Envía entrada de texto al dispositivo. Puede dirigirse a un elemento específico por selector, o escribir en el campo actualmente enfocado si no se proporciona selector.

Soporta entrada nativa de Android y entrada DOM de WebView. En modo WebView, establece el atributo value y despacha eventos input/change.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| text | string | ✓ | Texto a escribir |
| selector | string | | Selector XPath (nativo) o selector CSS (WebView) para enfocar antes de escribir |
| webview | boolean | | Si es `true`, escribe en un elemento DOM del WebView |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

Escribir en el campo enfocado:
```json
{ "text": "hello@example.com" }
```

Dirigirse a un elemento específico:
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

Escribir en WebView:
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
