# pw_query_selector

Encontrar o primeiro elemento DOM correspondente a um seletor no estilo Playwright no WebView.

## Descrição

Usa o motor de automação Playwright injetado para localizar o primeiro elemento que corresponde ao seletor. Retorna as propriedades, atributos e caixa delimitadora do elemento.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor no estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Exemplos

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
