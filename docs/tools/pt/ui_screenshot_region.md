# ui_screenshot_region

Capturar uma captura de tela de uma região específica da tela.

## Descrição

Tira uma captura de tela da tela inteira e a recorta para a região de pixels especificada. Retorna um PNG codificado em base64. Útil para capturar áreas específicas sem precisar de um seletor de elemento de UI.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| x | number | ✓ | Borda esquerda da região em pixels |
| y | number | ✓ | Borda superior da região em pixels |
| width | number | ✓ | Largura da região em pixels |
| height | number | ✓ | Altura da região em pixels |
| serial | string | | Serial opcional do dispositivo |

## Exemplos

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
