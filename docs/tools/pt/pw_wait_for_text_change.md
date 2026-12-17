# pw_wait_for_text_change

Aguarda até que o texto de um elemento atenda às condições contains/notContains.

## Descrição

Sonda o conteúdo de texto de um elemento em um WebView em intervalos configuráveis até que uma condição seja atendida: seja até que o texto contenha uma string específica (`containsText`) ou até que o texto não contenha mais uma string específica (`notContainsText`). Ambas as condições podem ser combinadas. A sondagem continua até que o tempo limite expire.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| originalText | string | ✓ | — | O conteúdo de texto original para comparação |
| selector | string | ✓ | — | Seletor de destino para observar o texto |
| serial | string |  | — | Serial opcional do dispositivo |
| timeoutMs | number |  | `5000` | Tempo máximo de espera em milissegundos |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Pelo menos um de `containsText` ou `notContainsText` deve ser fornecido
- Ambas as condições podem ser combinadas — a sondagem para quando ambas são satisfeitas
- Retorna `matched: false` (com `success: true`) se o tempo limite expirar sem correspondência

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button",
  "originalText": "Loading"
}
```
<!-- TOOL_EXAMPLES_END -->
