# pw_scroll_to

Rola um elemento (ou a página) para uma posição absoluta usando element.scrollTo().

## Descrição

Define a posição de rolagem para coordenadas x/y exatas. Se nenhum seletor for fornecido, rola o elemento de scroll do documento (rolagem em nível de página). Usa o motor de automação do Playwright injetado no WebView.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
| x | number | ✓ | Posição absoluta de rolagem horizontal em pixels |
| y | number | ✓ | Posição absoluta de rolagem vertical em pixels |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Define uma posição absoluta (ao contrário de `pw_scroll`, que usa um delta relativo)
- Use `x: 0, y: 0` para voltar ao topo

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 100,
  "y": 200
}
```
<!-- TOOL_EXAMPLES_END -->
