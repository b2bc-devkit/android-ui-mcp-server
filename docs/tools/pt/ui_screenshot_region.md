# ui_screenshot_region

Capturar uma captura de tela de uma região específica da tela.

## Descrição

Tira uma captura de tela da tela inteira e a recorta para a região de pixels especificada. Retorna um PNG codificado em base64. Útil para capturar áreas específicas sem precisar de um seletor de elemento de UI.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| height | number | ✓ | Altura da região em pixels |
| serial | string |  | Serial opcional do dispositivo |
| width | number | ✓ | Largura da região em pixels |
| x | number | ✓ | Borda esquerda da região em pixels |
| y | number | ✓ | Borda superior da região em pixels |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
