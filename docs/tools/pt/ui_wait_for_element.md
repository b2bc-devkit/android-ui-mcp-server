# ui_wait_for_element

Esperar que um elemento de UI apareça na tela.

## Descrição

Verifica repetidamente até que o elemento especificado se torne visível ou o tempo limite seja atingido. Funciona tanto no modo nativo UIAutomator quanto no modo DOM WebView. Útil para aguardar após navegação, carregamento de conteúdo ou mudanças de estado assíncronas.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|------------|--------|-----------|
| selector | string | ✓ | — | Nativo: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:`, ou texto simples. Seletor CSS quando `webview: true` |
| timeoutMs | number | | 10000 | Tempo máximo de espera em milissegundos |
| webview | boolean | | false | Se `true`, aguardar por um seletor CSS no DOM do WebView conectado |
| serial | string | | — | Serial opcional do dispositivo |

## Observações

- No modo WebView, `ui_webview connect` deve ser chamado primeiro
- Retorna informações do elemento (limites, atributos) em caso de sucesso
- Retorna um erro se o tempo limite for atingido sem encontrar o elemento

## Exemplos

```json
{ "selector": "@id:loadingSpinner", "timeoutMs": 15000 }
```

```json
{ "selector": ".dashboard-content", "webview": true, "timeoutMs": 10000 }
```
