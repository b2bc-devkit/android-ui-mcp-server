# ui_wait_for_element

Esperar que um elemento de UI apareça na tela.

## Descrição

Verifica repetidamente até que o elemento especificado se torne visível ou o tempo limite seja atingido. Funciona tanto no modo nativo UIAutomator quanto no modo DOM WebView. Útil para aguardar após navegação, carregamento de conteúdo ou mudanças de estado assíncronas.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
| timeoutMs | number |  | Tempo máximo de espera em milissegundos |
| xpath | string | ✓ | Nativo: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:`, ou texto simples. Seletor CSS quando `webview: true` |
<!-- TOOL_PARAMETERS_END -->

## Observações

- No modo WebView, `ui_webview connect` deve ser chamado primeiro
- Retorna informações do elemento (limites, atributos) em caso de sucesso
- Retorna um erro se o tempo limite for atingido sem encontrar o elemento

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
