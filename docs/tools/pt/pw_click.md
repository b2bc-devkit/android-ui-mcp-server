# pw_click

Clicar em um elemento em um WebView usando um seletor no estilo Playwright.

## Descrição

Localiza o elemento através do motor de automação Playwright injetado, depois clica nele. Suporta todos os tipos de seletores do Playwright, incluindo CSS, XPath, texto e seletores de papel (role).

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor no estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão WebView ativa (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Use `timeout` para controlar quanto tempo o Playwright aguarda o elemento ser clicável
- Use `timeoutMs` para controlar quanto tempo aguardar o script injetado responder

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
