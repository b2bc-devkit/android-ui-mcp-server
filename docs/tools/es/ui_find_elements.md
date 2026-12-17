# ui_find_elements

Encuentra todos los elementos de UI que coinciden con criterios dados en la jerarquía de vista actual.

## Descripción

Busca en la jerarquía de UI de UIAutomator2 (o DOM de WebView) elementos que coincidan con uno o más criterios. Soporta filtros por XPath, nombre de clase, texto, resource ID, descripción de contenido, nombre de paquete y clickeabilidad.

Cuando `webview: true`, consulta el DOM del WebView conectado usando un selector CSS.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo (solo modo UI nativa) |
| xpath | string | ✓ | Expresión XPath sin procesar. Los elementos son etiquetas `<node>`: `//node[@class="..."]` |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
