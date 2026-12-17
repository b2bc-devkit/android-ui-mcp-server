# ui_rotate

Girar a tela do dispositivo.

## Descrição

Define a orientação da tela para retrato, paisagem ou modo de rotação automática.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| direction | string | ✓ | Direção de rotação alvo. Valores permitidos: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
