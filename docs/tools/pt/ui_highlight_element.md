# ui_highlight_element

Destacar visualmente um elemento de UI na tela do dispositivo.

## Descrição

Desenha uma sobreposição ou borda colorida em um elemento de UI identificado por XPath. Útil para depuração por captura de tela — tire uma captura de tela após destacar para confirmar visualmente qual elemento foi direcionado.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
| xpath | string | ✓ | Seletor XPath identificando o elemento a destacar |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
