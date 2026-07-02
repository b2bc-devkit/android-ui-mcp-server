# pw_press

Pressionar uma tecla do teclado no contexto de um elemento selecionado no WebView.

## Descrição

Localiza o elemento através do motor de automação Playwright injetado e pressiona a tecla do teclado especificada. Útil para enviar formulários (Enter), alternar caixas de seleção (Space) ou disparar atalhos de teclado.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor no estilo Playwright para o elemento alvo |
| key | string | ✓ | — | Tecla do teclado a pressionar (ex.: `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| timeout | number | | padrão do navegador | Timeout da operação Playwright em milissegundos |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Exemplos

```json
{ "selector": "input[type='text']", "key": "Enter" }
```

```json
{ "selector": "#search", "key": "Escape" }
```
