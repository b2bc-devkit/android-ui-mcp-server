# ui_input_text

Digitar texto no campo de entrada atualmente fococado ou selecionado.

## Descrição

Envia entrada de texto ao dispositivo. Pode direcionar a um elemento específico por seletor, ou digitar no campo atualmente fococado se nenhum seletor for fornecido.

Suporta entrada nativa do Android e entrada DOM em WebView. No modo WebView, define o atributo de valor e despacha eventos de input/change.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
| text | string | ✓ | Texto a digitar |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
