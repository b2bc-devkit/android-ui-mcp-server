# pw_wait_for_selector

Aguardar um elemento correspondente a um seletor no estilo Playwright aparecer no WebView.

## Descrição

Usa o motor de automação Playwright injetado para sondar até que o elemento especificado esteja no estado desejado (`attached` ou `visible`). Lança uma exceção se o timeout for atingido.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor no estilo Playwright |
| timeout | number | | padrão do navegador | Timeout da operação Playwright em milissegundos |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos. Aumente quando o WebView ou a página estiver lento para responder |
| state | string | | — | `attached` ou `visible`. O padrão é o padrão do Playwright (`visible`) |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- `attached` — elemento existe no DOM (pode estar oculto)
- `visible` — elemento está visível na viewport

## Exemplos

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
