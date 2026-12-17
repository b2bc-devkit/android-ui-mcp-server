# pw_scroll

Rola um elemento ou a página por um delta relativo usando element.scrollBy().

## Descrição

Usa `scrollBy()` do JavaScript para rolar dentro de um WebView. Ao contrário de `ui_swipe`, que utiliza gestos de toque nativos via ADB, esta ferramenta funciona mesmo quando `touch-action` ou `pointer-events` do CSS bloqueiam gestos nativos de deslize de chegar ao conteúdo do WebView. Se nenhum seletor for fornecido, rola o elemento de scroll do documento (rolagem em nível de página).

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Serial opcional do dispositivo |
| x | number |  | `0` | Deslocamento horizontal de rolagem (padrão 0) |
| y | number |  | `0` | Deslocamento vertical de rolagem (padrão 0) |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Funciona mesmo quando `touch-action` ou `pointer-events` do CSS bloqueiam gestos de toque nativos
- Use valores positivos para rolar para baixo/direita, negativos para cima/esquerda
- Sem `selector`, rola a página inteira

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 0,
  "y": 300
}
```
<!-- TOOL_EXAMPLES_END -->
