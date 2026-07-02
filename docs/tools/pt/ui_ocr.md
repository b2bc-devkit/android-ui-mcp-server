# ui_ocr

Extrair texto da tela usando OCR (Reconhecimento Óptico de Caracteres).

## Descrição

Captura uma captura de tela e executa OCR para extrair o texto visível da tela ou de uma região específica. Retorna o texto junto com as coordenadas da caixa delimitadora para cada bloco de texto detectado.

Útil para ler texto renderizado em imagens, fontes personalizadas ou views desenhadas dinamicamente onde a árvore de acessibilidade do UIAutomator não possui atributos de texto.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| region | object | | Recortar para uma região específica da tela antes do OCR |
| region.x | number | | Borda esquerda em pixels |
| region.y | number | | Borda superior em pixels |
| region.width | number | | Largura em pixels |
| region.height | number | | Altura em pixels |
| serial | string | | Serial opcional do dispositivo |

## Exemplos

OCR de tela inteira:
```json
{}
```

OCR de região:
```json
{
  "region": { "x": 0, "y": 200, "width": 1080, "height": 300 }
}
```
