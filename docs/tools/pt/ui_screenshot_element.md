# ui_screenshot_element

Tirar uma captura de tela de um elemento de UI específico.

## Descrição

Captura apenas a área da tela ocupada pelo elemento de UI identificado pelo seletor XPath fornecido. Retorna um PNG codificado em base64 da região recortada do elemento.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
| xpath | string | ✓ | Seletor XPath para identificar o elemento |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
