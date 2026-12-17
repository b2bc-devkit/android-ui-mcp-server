# pw_react_click

Clica em um componente do React resolvendo sua árvore de fiber e invocando o handler diretamente de memoizedProps.

## Descrição

Ao contrário de `pw_click`, esta ferramenta usa APENAS o caminho do fiber do React — nenhum evento do DOM é disparado. Esta é a abordagem recomendada para aplicativos React 18+ onde o dispatch de `MouseEvent` sintético não se propaga através da delegação de eventos do React no contêiner raiz.

A ferramenta percorre a árvore de fiber de baixo para cima a partir do elemento do DOM correspondente para encontrar o handler mais próximo em `memoizedProps` e o chama com um objeto de evento sintético.

Suporta encontrar elementos por seletor CSS (`selector`) ou por conteúdo de texto visível (`textContent`). Use `eventType` para disparar `onClick` (padrão), `onContextMenu` ou `onMouseDown`. Use `maxFiberDepth` para controlar a profundidade da travessia da árvore de fiber (padrão: 15).

Retorna `success`, `foundAt` (profundidade do fiber), `elementTag` e `handlerName`.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Seletor CSS para encontrar o elemento de destino. `selector` ou `textContent` é obrigatório |
| textContent | string | | — | Encontra o elemento mais específico cujo textContent contém esta string. Preferido em vez de `selector` para componentes do React que não possuem classes CSS estáveis |
| eventType | string | | click | Qual handler de evento do React invocar: `click` (onClick), `contextmenu` (onContextMenu), ou `mousedown` (onMouseDown) |
| maxFiberDepth | number | | 15 | Quantos níveis acima na árvore de fiber do React procurar pelo handler |
| payload | object | | — | Propriedades adicionais do evento sintético para mesclar (ex. `{ clientX: 100, clientY: 200 }`) |
| timeout | number | | 30000 | Tempo limite em milissegundos para aguardar a visibilidade do elemento ao usar `selector` |
| timeoutMs | number | | 30000 | Tempo limite RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Nenhum evento do DOM é disparado — apenas o handler do React é invocado diretamente
- Preferido em vez de `pw_click` para aplicativos React 18+
- Use `textContent` quando o alvo não possui um seletor CSS estável

## Exemplos

```json
{ "selector": "#submit" }
```

```json
{ "textContent": "Submit", "eventType": "click" }
```

```json
{ "textContent": "Menu", "eventType": "contextmenu" }
```
