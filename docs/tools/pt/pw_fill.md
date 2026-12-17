# pw_fill

Preencher um elemento de entrada com um valor usando um seletor no estilo Playwright.

## Descrição

Localiza um elemento de input/textarea no WebView conectado através do motor de automação Playwright injetado, limpa-o e digita o valor especificado.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor no estilo Playwright direcionado ao elemento de entrada |
| serial | string |  | Serial opcional do dispositivo |
| value | string | ✓ | Valor a preencher no input |
<!-- TOOL_PARAMETERS_END -->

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
