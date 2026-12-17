# pw_query_selector_all

Encontrar todos os elementos DOM correspondentes a um seletor no estilo Playwright no WebView.

## Descrição

Usa o motor de automação Playwright injetado para localizar todos os elementos que correspondem ao seletor. Retorna uma lista de elementos com suas propriedades, atributos e caixas delimitadoras.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor no estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Exemplos

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
