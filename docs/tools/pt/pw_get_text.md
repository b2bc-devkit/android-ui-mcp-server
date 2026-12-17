# pw_get_text

Obter o conteúdo de texto de um elemento no WebView.

## Descrição

Localiza o elemento através do motor de automação Playwright injetado e retorna seu conteúdo de texto completo (`element.textContent`), sem espaços em branco no início/fim.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor no estilo Playwright |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Exemplos

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
