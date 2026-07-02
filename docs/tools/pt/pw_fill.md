# pw_fill

Preencher um elemento de entrada com um valor usando um seletor no estilo Playwright.

## Descrição

Localiza um elemento de input/textarea no WebView conectado através do motor de automação Playwright injetado, limpa-o e digita o valor especificado.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor no estilo Playwright direcionado ao elemento de entrada |
| value | string | ✓ | — | Valor a preencher no input |
| timeout | number | | padrão do navegador | Timeout da operação Playwright em milissegundos |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos. Aumente quando o WebView ou a página estiver lento para responder |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Limpa o valor existente antes de preencher
- Use `pw_press` com `Enter` após preencher para enviar formulários

## Exemplos

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
