# ui_find_by_image

Encontrar um elemento de UI correspondendo a uma imagem de modelo na tela.

## Descrição

Pega uma imagem de modelo (seja de um caminho de arquivo ou codificada em base64) e a procura na tela atual do dispositivo usando correspondência de modelo. Retorna a(s) coordenada(s) da tela onde o modelo foi encontrado.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial do dispositivo opcional |
| templateBase64 | string | ✓ | Imagem de modelo codificada em base64 |
| threshold | number |  | Limiar de correspondência (0–1). Maior = correspondência mais rigorosa |
<!-- TOOL_PARAMETERS_END -->

## Notas

- A imagem de modelo deve ser uma porção recortada da tela na mesma resolução do dispositivo.
- Valores menores de `threshold` permitem correspondência mais tolerante, mas podem retornar falsos positivos.

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "templateBase64": "<base64-encoded-image>"
}
```
<!-- TOOL_EXAMPLES_END -->
