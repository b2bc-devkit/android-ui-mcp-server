# pw_poll_eval

Executa pw_eval repetidamente até que a condição de parada seja atendida ou maxIterations seja alcançado.

## Descrição

Avalia repetidamente uma expressão JavaScript em um WebView até que uma condição de parada seja atendida ou `maxIterations` seja alcançado. A condição de parada é uma expressão booleana de JavaScript avaliada com uma variável local `result` da iteração atual. Útil para aguardar mudanças de estado assíncronas que não podem ser observadas através de uma única eval.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| expression | string | sim | — | Expressão JavaScript executada a cada iteração |
| stopCondition | string | sim | — | Expressão booleana de JavaScript avaliada com a variável local `result` da iteração atual |
| maxIterations | number | sim | — | Número máximo de iterações de sondagem |
| intervalMs | number | sim | — | Atraso entre iterações em milissegundos |
| returnAll | boolean | | false | Quando true, retorna todos os resultados das iterações; caso contrário, apenas o último |
| timeoutMs | number | | 30000 | Tempo limite RPC por iteração para evaluate |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- A expressão `stopCondition` tem acesso a uma variável local `result` vinculada ao valor da iteração atual
- Use `returnAll: true` para inspecionar o histórico completo de sondagem

## Exemplos

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
