# ui_get_element_bounds

Obter a caixa delimitadora e as coordenadas centrais de um elemento de UI.

## Descrição

Busca na hierarquia de UI um elemento que corresponda aos critérios fornecidos e retorna seus limites na tela (`left`, `top`, `right`, `bottom`) e coordenadas centrais (`centerX`, `centerY`).

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
| xpath | string | ✓ | XPath bruto, ex.: `//node[@text="OK"]` |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
