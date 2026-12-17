# adb_forward_port

Gerenciar o encaminhamento de portas ADB entre a máquina host e o dispositivo Android.

## Descrição

Encaminha uma porta TCP local na máquina host para uma porta ou socket abstrato no dispositivo. Também suporta encaminhamento reverso (dispositivo → host) e listagem ou remoção de encaminhamentos existentes.

### Ações

| Ação | Descrição |
|--------|-------------|
| `add` | Encaminhar `host tcp:<localPort>` → `device <remote>` |
| `remove` | Remover uma regra de encaminhamento para `localPort` |
| `list` | Listar todos os encaminhamentos de porta ativos |

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| local | string | ✓ | Especificação do endpoint local, ex. 'tcp:8080' |
| remote | string | ✓ | Alvo no dispositivo, ex.: `tcp:8080` ou `localabstract:my_socket` |
| serial | string | ✓ | Serial do dispositivo opcional |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "serial": "emulator-5554",
  "local": "tcp:8080",
  "remote": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
