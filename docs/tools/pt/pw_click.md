# pw_click

Clicar em um elemento em um WebView usando um seletor no estilo Playwright.

## Descrição

Localiza o elemento através do motor de automação Playwright injetado, depois clica nele. Suporta todos os tipos de seletores do Playwright, incluindo CSS, XPath, texto e seletores de papel (role).

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor no estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| timeout | number | | padrão do navegador | Timeout da operação Playwright em milissegundos |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos. Aumente quando o WebView ou a página estiver lento para responder |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer uma conexão WebView ativa (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Use `timeout` para controlar quanto tempo o Playwright aguarda o elemento ser clicável
- Use `timeoutMs` para controlar quanto tempo aguardar o script injetado responder

## Exemplos

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
