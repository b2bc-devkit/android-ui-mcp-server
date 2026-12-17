# pw_query_selector

Encontrar o primeiro elemento DOM correspondente a um seletor no estilo Playwright no WebView.

## Descrição

Usa o motor de automação Playwright injetado para localizar o primeiro elemento que corresponde ao seletor. Retorna as propriedades, atributos e caixa delimitadora do elemento.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor no estilo Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
