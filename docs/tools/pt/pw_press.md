# pw_press

Pressionar uma tecla do teclado no contexto de um elemento selecionado no WebView.

## Descrição

Localiza o elemento através do motor de automação Playwright injetado e pressiona a tecla do teclado especificada. Útil para enviar formulários (Enter), alternar caixas de seleção (Space) ou disparar atalhos de teclado.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| key | string | ✓ | Tecla do teclado a pressionar (ex.: `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "key": "Enter"
}
```
<!-- TOOL_EXAMPLES_END -->
