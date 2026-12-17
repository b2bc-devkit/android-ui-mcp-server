# ui_find_by_image

Encontrar um elemento de UI correspondendo a uma imagem de modelo na tela.

## Descrição

Pega uma imagem de modelo (seja de um caminho de arquivo ou codificada em base64) e a procura na tela atual do dispositivo usando correspondência de modelo. Retorna a(s) coordenada(s) da tela onde o modelo foi encontrado.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| templatePath | string | (ou base64) | — | Caminho para o arquivo de imagem de modelo |
| templateBase64 | string | (ou path) | — | Imagem de modelo codificada em base64 |
| threshold | number | | 0.8 | Limiar de correspondência (0–1). Maior = correspondência mais rigorosa |
| returnAll | boolean | | false | Retornar todas as correspondências acima do limiar. O padrão retorna apenas a melhor correspondência. |
| serial | string | | — | Serial do dispositivo opcional |

## Notas

- A imagem de modelo deve ser uma porção recortada da tela na mesma resolução do dispositivo.
- Valores menores de `threshold` permitem correspondência mais tolerante, mas podem retornar falsos positivos.

## Exemplos

```json
{
  "templatePath": "/path/to/button_template.png",
  "threshold": 0.9
}
```

```json
{
  "templateBase64": "<base64 string>",
  "returnAll": true,
  "threshold": 0.75
}
```
