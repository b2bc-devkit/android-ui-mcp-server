# pw_wait_for_selector

Aguardar um elemento correspondente a um seletor no estilo Playwright aparecer no WebView.

## Descrição

Usa o motor de automação Playwright injetado para sondar até que o elemento especificado esteja no estado desejado (`attached` ou `visible`). Lança uma exceção se o timeout for atingido.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor no estilo Playwright |
| serial | string |  | — | Serial opcional do dispositivo |
| timeoutMs | number |  | `5000` | Timeout de RPC CDP em milissegundos. Aumente quando o WebView ou a página estiver lento para responder |
<!-- TOOL_PARAMETERS_END -->

## Notas

- `attached` — elemento existe no DOM (pode estar oculto)
- `visible` — elemento está visível na viewport

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
