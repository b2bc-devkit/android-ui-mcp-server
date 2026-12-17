# pw_get_react_fiber_key

Descobre automaticamente o prefixo da chave interna de fiber do React usado no WebView atual.

## Descrição

O React anexa propriedades internas como `__reactProps$<key>` e `__reactFiber$<key>` aos elementos do DOM, onde `<key>` é uma string aleatória que muda a cada recompilação/reinstalação do aplicativo. Esta ferramenta inspeciona o primeiro filho de `#root` (ou `document.body`) e retorna:
- `keys`: todas as chaves de propriedades internas do React encontradas no elemento
- `fiberKeyPrefix`: o sufixo aleatório compartilhado (ex. `abc123def`) que pode ser usado com `pw_eval`

Uma única chamada substitui o padrão manual de descoberta com `pw_eval`.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor no estilo Playwright |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- O prefixo da chave de fiber muda a cada recompilação/reinstalação — execute novamente após reinstalar o aplicativo de destino
- Use o `fiberKeyPrefix` retornado com `pw_eval` para acessar as estruturas internas do React

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
