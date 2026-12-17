# ui_click

Hace clic en un elemento de UI en el dispositivo Android.

## Descripción

Hace clic en un elemento de UI identificado por un selector XPath, o toca en coordenadas específicas de la pantalla. Los selectores XPath se evalúan contra el volcado en vivo de la jerarquía de UI de UIAutomator2.

### Patrones Comunes de XPath

| Patrón | Ejemplo |
|---------|---------|
| Por texto | `//node[@text='Button Text']` |
| Por resource ID | `//node[@resource-id='com.example:id/submit']` |
| Por clase | `//node[@class='android.widget.Button']` |
| Por content-desc | `//node[@content-desc='Menu']` |
| Combinado | `//node[@class='android.widget.Button' and @text='OK']` |
| Contiene texto | `//node[contains(@text, 'Hello')]` |

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| x | number |  | Coordenada X para toque directo |
| xpath | string |  | Selector XPath para encontrar el elemento |
| y | number |  | Coordenada Y para toque directo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
