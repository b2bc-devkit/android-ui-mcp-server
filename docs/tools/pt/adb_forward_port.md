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

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`, `remove`, ou `list` |
| localPort | number | (add/remove) | Porta TCP do lado do host |
| remote | string | (add) | Alvo no dispositivo, ex.: `tcp:8080` ou `localabstract:my_socket` |
| serial | string | | Serial do dispositivo opcional |

## Exemplos

```json
{ "action": "add", "localPort": 8080, "remote": "tcp:8080" }
```

```json
{ "action": "list" }
```

```json
{ "action": "remove", "localPort": 8080 }
```
