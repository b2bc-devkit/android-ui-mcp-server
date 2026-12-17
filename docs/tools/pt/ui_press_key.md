# ui_press_key

Enviar um evento de tecla ao dispositivo Android.

## Descrição

Envia um evento `KEYCODE_*` via `adb shell input keyevent`. Suporta teclas nomeadas (ex.: `home`, `back`, `enter`, `volume_up`) e códigos de tecla numéricos diretos.

### Nomes de Teclas Comuns

| Tecla | Descrição |
|-------|-----------|
| `home` | Botão Home (KEYCODE_HOME) |
| `back` | Botão Voltar (KEYCODE_BACK) |
| `enter` | Tecla Enter |
| `space` | Barra de espaço |
| `delete` / `backspace` | Delete/backspace |
| `volume_up` / `volume_down` | Teclas de volume |
| `power` | Botão Power |
| `dpad_up/down/left/right` | Navegação D-pad |
| `copy` / `paste` / `cut` | Atalhos da área de transferência |
| `screenshot` | Tecla de captura de tela |
| `app_switch` | Tecla de aplicativos recentes |
| `escape` | Tecla Escape |

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| keycode | string | ✓ | Nome da tecla (veja a tabela) ou um código de tecla numérico do Android |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
