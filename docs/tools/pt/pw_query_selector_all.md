# pw_query_selector_all

Encontrar todos os elementos DOM correspondentes a um seletor no estilo Playwright no WebView.

## Descrição

Usa o motor de automação Playwright injetado para localizar todos os elementos que correspondem ao seletor. Retorna uma lista de elementos com suas propriedades, atributos e caixas delimitadoras.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor no estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
