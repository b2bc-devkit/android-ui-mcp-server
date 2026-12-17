# ui_click

Clicar em um elemento de UI no dispositivo Android.

## Descrição

Clica em um elemento de UI identificado por um seletor XPath, ou toca em coordenadas específicas da tela. Seletores XPath são avaliados em relação ao dump da hierarquia de UI do UIAutomator2 em tempo real.

### Padrões Comuns de XPath

| Padrão | Exemplo |
|---------|---------|
| Por texto | `//node[@text='Button Text']` |
| Por resource ID | `//node[@resource-id='com.example:id/submit']` |
| Por classe | `//node[@class='android.widget.Button']` |
| Por content-desc | `//node[@content-desc='Menu']` |
| Combinado | `//node[@class='android.widget.Button' and @text='OK']` |
| Contém texto | `//node[contains(@text, 'Hello')]` |

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial do dispositivo opcional |
| x | number |  | Coordenada X para toque direto |
| xpath | string |  | Seletor XPath para encontrar o elemento |
| y | number |  | Coordenada Y para toque direto |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
