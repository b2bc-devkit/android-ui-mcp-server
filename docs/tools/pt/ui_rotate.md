# ui_rotate

Girar a tela do dispositivo.

## Descrição

Define a orientação da tela para retrato, paisagem ou modo de rotação automática.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| orientation | string | ✓ | `portrait`, `landscape`, `portrait_reverse`, `landscape_reverse`, ou `auto` |
| serial | string | | Serial opcional do dispositivo |

## Exemplos

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
