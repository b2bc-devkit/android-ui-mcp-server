# adb_screenshot

Capturar uma captura de tela do dispositivo Android conectado.

## Descrição

Captura a tela atual e a retorna como um PNG codificado em base64. Opcionalmente recorta para uma região específica da tela.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| outputPath | string | | Caminho local para salvar a captura de tela (opcional — usa um diretório temporário se não fornecido) |
| region | object | | Recortar para uma região específica da tela em pixels |
| region.x | number | (se region) | Borda esquerda da região em pixels |
| region.y | number | (se region) | Borda superior da região em pixels |
| region.width | number | (se region) | Largura da região em pixels |
| region.height | number | (se region) | Altura da região em pixels |
| serial | string | | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |

## Notas

- Sempre retorna um PNG codificado em base64 independentemente de `outputPath`.
- Use `region` para capturas de tela recortadas, ex.: para capturar apenas a área de um elemento de UI específico.

## Exemplos

Tela cheia:
```json
{}
```

Região recortada:
```json
{
  "region": { "x": 0, "y": 0, "width": 400, "height": 200 }
}
```
