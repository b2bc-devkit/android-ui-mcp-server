# ui_scroll_to

Rolar a tela ou um contêiner rolável para trazer um elemento à vista.

## Descrição

Rola na direção especificada até que o elemento alvo esteja visível, ou rola até um elemento específico identificado por um seletor. Suporta contêineres roláveis nativos de UI.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| selector | string | | Seletor XPath do elemento alvo para o qual rolar |
| direction | string | | Direção de rolagem: `up`, `down`, `left`, `right` |
| scrollSteps | number | | Número de passos de rolagem (padrão: 5) |
| containerSelector | string | | XPath do contêiner rolável (padrão: primeira view rolável) |
| serial | string | | Serial opcional do dispositivo |

## Exemplos

Rolar para baixo até o elemento ficar visível:
```json
{ "selector": "//node[@text='Footer']", "direction": "down" }
```

Rolar para a esquerda em uma lista horizontal:
```json
{ "direction": "left", "scrollSteps": 3 }
```
