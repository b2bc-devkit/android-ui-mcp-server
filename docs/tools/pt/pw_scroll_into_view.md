# pw_scroll_into_view

Rola um elemento para dentro da viewport visível usando element.scrollIntoView().

## Descrição

Rola o elemento correspondente para o centro da viewport com comportamento suave. Útil para trazer elementos fora da tela para a vista antes de interagir com eles. Usa o motor de automação do Playwright injetado no WebView.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor CSS/Playwright do elemento a ser rolado para a vista |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Rola o elemento para o centro da viewport com comportamento suave
- Útil antes de clicar ou inspecionar elementos fora da tela

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
