# pw_react_set_input

Define um valor em um input controlado do React usando o setter nativo e disparando eventos input/change.

## Descrição

Define um valor em um input controlado do React usando o setter nativo de valor e disparando eventos `input`/`change` para acionar as atualizações de estado do React. Isso ignora o sistema de eventos sintéticos do React e atualiza diretamente o valor do input do DOM subjacente, o que é necessário para componentes controlados do React que ignoram atribuições programáticas de `value` feitas via mutação padrão do DOM.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor CSS para o elemento de entrada de destino |
| serial | string |  | Serial opcional do dispositivo |
| value | string | ✓ | Valor a ser definido no input |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Usa o setter nativo de valor para ignorar a proteção de input controlado do React
- Dispara eventos `input` e `change` por padrão para acionar as atualizações de estado do React
- Use `events` para personalizar quais eventos são disparados após definir o valor

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "input[name='email']",
  "value": "user@example.com"
}
```
<!-- TOOL_EXAMPLES_END -->
