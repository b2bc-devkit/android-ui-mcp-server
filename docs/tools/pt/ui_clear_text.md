# ui_clear_text

Limpar texto de um campo de entrada por seletor (UI nativa ou DOM do WebView).

## Descrição

No **modo nativo**: resolve o campo por seletor, clica nele, seleciona todo o texto e o exclui. Se o seletor não corresponder, tenta automaticamente encontrar o `EditText` atualmente focado como fallback.

No **modo WebView** (`webview: true`): limpa o texto no DOM do WebView conectado usando um seletor CSS.

### Formatos de Seletor (Modo Nativo)

| Formato | Exemplo |
|--------|---------|
| Texto simples (valor atual do campo) | `Hello World` |
| Resource ID | `@id:com.example:id/emailInput` |
| Nome da classe | `@class:android.widget.EditText` |
| Descrição de conteúdo | `@desc:Email address` |
| XPath | `//node[@text='...']` |

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor (veja os formatos acima). Para o modo WebView, use um seletor CSS. |
| webview | boolean | | Se `true`, limpa o texto no DOM do WebView conectado usando seletor CSS |
| serial | string | | Serial do dispositivo opcional |

## Exemplos

```json
{ "selector": "@id:com.example:id/emailInput" }
```

```json
{ "selector": "#email-input", "webview": true }
```
