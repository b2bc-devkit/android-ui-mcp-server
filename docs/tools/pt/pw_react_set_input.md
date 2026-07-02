# pw_react_set_input

Define um valor em um input controlado do React usando o setter nativo e disparando eventos input/change.

## Descrição

Define um valor em um input controlado do React usando o setter nativo de valor e disparando eventos `input`/`change` para acionar as atualizações de estado do React. Isso ignora o sistema de eventos sintéticos do React e atualiza diretamente o valor do input do DOM subjacente, o que é necessário para componentes controlados do React que ignoram atribuições programáticas de `value` feitas via mutação padrão do DOM.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | sim | — | Seletor CSS para o elemento de entrada de destino |
| value | string | sim | — | Valor a ser definido no input |
| events | string[] | | ["input", "change"] | Eventos a serem disparados após definir o valor |
| timeoutMs | number | | 30000 | Tempo limite RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Usa o setter nativo de valor para ignorar a proteção de input controlado do React
- Dispara eventos `input` e `change` por padrão para acionar as atualizações de estado do React
- Use `events` para personalizar quais eventos são disparados após definir o valor

## Exemplos

```json
{ "selector": "#email", "value": "user@example.com" }
```

```json
{ "selector": "input[name='qty']", "value": "3", "events": ["input"] }
```
