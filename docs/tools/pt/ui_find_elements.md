# ui_find_elements

Encontrar todos os elementos de UI correspondentes a critérios fornecidos na hierarquia de visualização atual.

## Descrição

Busca na hierarquia de UI do UIAutomator2 (ou DOM do WebView) por elementos correspondentes a um ou mais critérios. Suporta filtros por XPath, nome de classe, texto, resource ID, descrição de conteúdo, nome do pacote e clicabilidade.

Quando `webview: true`, consulta o DOM do WebView conectado usando um seletor CSS.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial do dispositivo opcional (apenas modo UI nativa) |
| xpath | string | ✓ | Expressão XPath bruta. Elementos são tags `<node>`: `//node[@class="..."]` |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
