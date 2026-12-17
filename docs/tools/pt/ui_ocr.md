# ui_ocr

Extrair texto da tela usando OCR (Reconhecimento Óptico de Caracteres).

## Descrição

Captura uma captura de tela e executa OCR para extrair o texto visível da tela ou de uma região específica. Retorna o texto junto com as coordenadas da caixa delimitadora para cada bloco de texto detectado.

Útil para ler texto renderizado em imagens, fontes personalizadas ou views desenhadas dinamicamente onde a árvore de acessibilidade do UIAutomator não possui atributos de texto.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| language | string |  | `eng` | Código de idioma OCR (padrão: eng). Exemplos: eng, pol, deu, fra, spa |
| region | object |  | — | Recortar para uma região específica da tela antes do OCR |
| returnWords | boolean |  | `false` | Incluir caixas delimitadoras no nível de palavras no resultado (padrão: false) |
| serial | string |  | — | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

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
