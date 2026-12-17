# ui_clear_text

Borra texto de un campo de entrada por selector (UI nativa o DOM de WebView).

## Descripción

En **modo nativo**: resuelve el campo por selector, hace clic en él, selecciona todo el texto y lo elimina. Si el selector no coincide, intenta automáticamente encontrar el `EditText` actualmente enfocado como alternativa.

En **modo WebView** (`webview: true`): borra texto en el DOM del WebView conectado usando un selector CSS.

### Formatos de Selector (Modo Nativo)

| Formato | Ejemplo |
|--------|---------|
| Texto plano (valor actual del campo) | `Hello World` |
| Resource ID | `@id:com.example:id/emailInput` |
| Nombre de clase | `@class:android.widget.EditText` |
| Descripción de contenido | `@desc:Email address` |
| XPath | `//node[@text='...']` |

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
