# ui_input_text

Digitar texto no campo de entrada atualmente fococado ou selecionado.

## Descrição

Envia entrada de texto ao dispositivo. Pode direcionar a um elemento específico por seletor, ou digitar no campo atualmente fococado se nenhum seletor for fornecido.

Suporta entrada nativa do Android e entrada DOM em WebView. No modo WebView, define o atributo de valor e despacha eventos de input/change.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| text | string | ✓ | Texto a digitar |
| selector | string | | Seletor XPath (nativo) ou seletor CSS (WebView) para focar antes de digitar |
| webview | boolean | | Se `true`, digitar em um elemento DOM do WebView |
| serial | string | | Serial opcional do dispositivo |

## Exemplos

Digitar no campo fococado:
```json
{ "text": "hello@example.com" }
```

Direcionar a um elemento específico:
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

Digitar em WebView:
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
