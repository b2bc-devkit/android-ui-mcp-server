# pw_wait_for_text_change

Aguarda até que o texto de um elemento atenda às condições contains/notContains.

## Descrição

Sonda o conteúdo de texto de um elemento em um WebView em intervalos configuráveis até que uma condição seja atendida: seja até que o texto contenha uma string específica (`containsText`) ou até que o texto não contenha mais uma string específica (`notContainsText`). Ambas as condições podem ser combinadas. A sondagem continua até que o tempo limite expire.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | | body | Seletor de destino para observar o texto |
| containsText | string | | — | Aguardar até que o texto inclua esta string |
| notContainsText | string | | — | Aguardar até que o texto não inclua mais esta string |
| timeoutMs | number | sim | — | Tempo máximo de espera em milissegundos |
| pollIntervalMs | number | | 3000 | Intervalo de sondagem em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Pelo menos um de `containsText` ou `notContainsText` deve ser fornecido
- Ambas as condições podem ser combinadas — a sondagem para quando ambas são satisfeitas
- Retorna `matched: false` (com `success: true`) se o tempo limite expirar sem correspondência

## Exemplos

```json
{
  "selector": ".status",
  "containsText": "Ready",
  "timeoutMs": 30000
}
```

```json
{
  "selector": "#modal",
  "notContainsText": "Loading",
  "timeoutMs": 60000,
  "pollIntervalMs": 1000
}
```
