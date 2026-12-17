# pw_poll_eval

Executa pw_eval repetidamente até que a condição de parada seja atendida ou maxIterations seja alcançado.

## Descrição

Avalia repetidamente uma expressão JavaScript em um WebView até que uma condição de parada seja atendida ou `maxIterations` seja alcançado. A condição de parada é uma expressão booleana de JavaScript avaliada com uma variável local `result` da iteração atual. Útil para aguardar mudanças de estado assíncronas que não podem ser observadas através de uma única eval.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | Expressão JavaScript executada a cada iteração |
| intervalMs | number |  | `500` | Atraso entre iterações em milissegundos |
| serial | string |  | — | Serial opcional do dispositivo |
| timeoutMs | number |  | `5000` | Tempo limite RPC por iteração para evaluate |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- A expressão `stopCondition` tem acesso a uma variável local `result` vinculada ao valor da iteração atual
- Use `returnAll: true` para inspecionar o histórico completo de sondagem

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "expression": "document.readyState"
}
```
<!-- TOOL_EXAMPLES_END -->
