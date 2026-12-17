# pw_react_click

Clica em um componente do React resolvendo sua árvore de fiber e invocando o handler diretamente de memoizedProps.

## Descrição

Ao contrário de `pw_click`, esta ferramenta usa APENAS o caminho do fiber do React — nenhum evento do DOM é disparado. Esta é a abordagem recomendada para aplicativos React 18+ onde o dispatch de `MouseEvent` sintético não se propaga através da delegação de eventos do React no contêiner raiz.

A ferramenta percorre a árvore de fiber de baixo para cima a partir do elemento do DOM correspondente para encontrar o handler mais próximo em `memoizedProps` e o chama com um objeto de evento sintético.

Suporta encontrar elementos por seletor CSS (`selector`) ou por conteúdo de texto visível (`textContent`). Use `eventType` para disparar `onClick` (padrão), `onContextMenu` ou `onMouseDown`. Use `maxFiberDepth` para controlar a profundidade da travessia da árvore de fiber (padrão: 15).

Retorna `success`, `foundAt` (profundidade do fiber), `elementTag` e `handlerName`.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor CSS para encontrar o elemento de destino. `selector` ou `textContent` é obrigatório |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Nenhum evento do DOM é disparado — apenas o handler do React é invocado diretamente
- Preferido em vez de `pw_click` para aplicativos React 18+
- Use `textContent` quando o alvo não possui um seletor CSS estável

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
