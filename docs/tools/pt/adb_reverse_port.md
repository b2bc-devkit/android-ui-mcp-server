# adb_reverse_port

Gerenciar encaminhamento reverso de portas ADB do dispositivo para a máquina host.

## Descrição

Encaminha reversamente uma porta no dispositivo Android para uma porta na máquina host. Isso permite que aplicativos em execução no dispositivo se conectem a serviços em execução na máquina de desenvolvimento (ex.: um servidor de API local).

### Ações

| Ação | Descrição |
|--------|-------------|
| `add` | Encaminhar `device tcp:<remotePort>` → `host tcp:<localPort>` |
| `remove` | Remover uma regra de encaminhamento reverso |
| `list` | Listar todos os encaminhamentos reversos ativos |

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
  "remote": "tcp:8080",
  "local": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
