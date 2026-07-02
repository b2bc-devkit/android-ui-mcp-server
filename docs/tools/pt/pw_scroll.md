# pw_scroll

Rola um elemento ou a página por um delta relativo usando element.scrollBy().

## Descrição

Usa `scrollBy()` do JavaScript para rolar dentro de um WebView. Ao contrário de `ui_swipe`, que utiliza gestos de toque nativos via ADB, esta ferramenta funciona mesmo quando `touch-action` ou `pointer-events` do CSS bloqueiam gestos nativos de deslize de chegar ao conteúdo do WebView. Se nenhum seletor for fornecido, rola o elemento de scroll do documento (rolagem em nível de página).

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Seletor CSS/Playwright do elemento rolável (opcional — padrão é a página) |
| deltaX | number | | 0 | Delta de rolagem horizontal em pixels (positivo = direita) |
| deltaY | number | | 0 | Delta de rolagem vertical em pixels (positivo = baixo) |
| timeoutMs | number | | 30000 | Tempo limite RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Funciona mesmo quando `touch-action` ou `pointer-events` do CSS bloqueiam gestos de toque nativos
- Use valores positivos para rolar para baixo/direita, negativos para cima/esquerda
- Sem `selector`, rola a página inteira

## Exemplos

```json
{ "deltaY": 300 }
```

```json
{ "selector": ".scroll-container", "deltaY": 500 }
```

```json
{ "deltaY": -200 }
```
