# adb_screenshot

Capturar uma captura de tela do dispositivo Android conectado.

## Descrição

Captura a tela atual e a retorna como um PNG codificado em base64. Opcionalmente recorta para uma região específica da tela.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| outputPath | string |  | Caminho local para salvar a captura de tela (opcional — usa um diretório temporário se não fornecido) |
| quality | number |  | Qualidade JPEG opcional (1-100). Se especificada, o mimeType pretendido é image/jpeg (PNG ainda é retornado por enquanto) |
| region | object |  | Recortar para uma região específica da tela em pixels |
| scale | number |  | Fator de escala opcional a aplicar à captura de tela |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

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
