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

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`, `remove`, ou `list` |
| remotePort | number | (add/remove) | Porta TCP do lado do dispositivo |
| localPort | number | (add) | Porta TCP do lado do host para encaminhar |
| serial | string | | Serial do dispositivo opcional |

## Exemplos

```json
{ "action": "add", "remotePort": 3000, "localPort": 3000 }
```

```json
{ "action": "list" }
```
