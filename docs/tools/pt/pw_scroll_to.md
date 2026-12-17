# pw_scroll_to

Rola um elemento (ou a página) para uma posição absoluta usando element.scrollTo().

## Descrição

Define a posição de rolagem para coordenadas x/y exatas. Se nenhum seletor for fornecido, rola o elemento de scroll do documento (rolagem em nível de página). Usa o motor de automação do Playwright injetado no WebView.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Seletor CSS/Playwright do elemento rolável (opcional — padrão é a página) |
| x | number | | 0 | Posição absoluta de rolagem horizontal em pixels |
| y | number | | 0 | Posição absoluta de rolagem vertical em pixels |
| timeoutMs | number | | 30000 | Tempo limite RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Define uma posição absoluta (ao contrário de `pw_scroll`, que usa um delta relativo)
- Use `x: 0, y: 0` para voltar ao topo

## Exemplos

```json
{ "x": 0, "y": 0 }
```

```json
{ "selector": ".scroll-container", "x": 0, "y": 500 }
```
