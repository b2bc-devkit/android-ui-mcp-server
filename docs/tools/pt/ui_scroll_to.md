# ui_scroll_to

Rolar a tela ou um contêiner rolável para trazer um elemento à vista.

## Descrição

Rola na direção especificada até que o elemento alvo esteja visível, ou rola até um elemento específico identificado por um seletor. Suporta contêineres roláveis nativos de UI.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
| xpath | string | ✓ | Seletor XPath do elemento alvo para o qual rolar |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
