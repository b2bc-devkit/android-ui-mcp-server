# pw_get_text

Obter o conteúdo de texto de um elemento no WebView.

## Descrição

Localiza o elemento através do motor de automação Playwright injetado e retorna seu conteúdo de texto completo (`element.textContent`), sem espaços em branco no início/fim.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor no estilo Playwright |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
