# pw_find_interactive

Encontra elementos interativos com metadados opcionais de handlers do React.

## Descrição

Consulta todos os elementos interativos (botões, inputs, links, alvos de menu de contexto) no WebView, extrai seu caminho CSS, retângulo delimitador e tipos de handlers do React, e então filtra pela categoria solicitada. Útil para descobrir o que pode ser clicado ou receber foco em um WebView sem inspecionar manualmente o DOM.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Reporta metadados de handlers do React (ex. `onClick`, `onMouseDown`) quando disponíveis
- Use `filter` para restringir os resultados a um tipo de elemento específico

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
