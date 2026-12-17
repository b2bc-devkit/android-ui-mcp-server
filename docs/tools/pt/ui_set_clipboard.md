# ui_set_clipboard

Definir o conteúdo da área de transferência do Android para um valor de texto fornecido.

## Descrição

Escreve o texto fornecido na área de transferência do dispositivo. O texto pode então ser colado pelo usuário ou por automação usando Ctrl+V / `ui_press_key paste`.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo quando vários dispositivos estão conectados |
| text | string | ✓ | Texto a escrever na área de transferência |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

```json
{ "text": "Hello from clipboard!" }
```
