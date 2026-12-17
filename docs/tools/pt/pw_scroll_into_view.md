# pw_scroll_into_view

Rola um elemento para dentro da viewport visível usando element.scrollIntoView().

## Descrição

Rola o elemento correspondente para o centro da viewport com comportamento suave. Útil para trazer elementos fora da tela para a vista antes de interagir com eles. Usa o motor de automação do Playwright injetado no WebView.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | sim | — | Seletor CSS/Playwright do elemento a ser rolado para a vista |
| timeoutMs | number | | 30000 | Tempo limite RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Rola o elemento para o centro da viewport com comportamento suave
- Útil antes de clicar ou inspecionar elementos fora da tela

## Exemplos

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": ".list-item:nth-child(42)", "timeoutMs": 10000 }
```
