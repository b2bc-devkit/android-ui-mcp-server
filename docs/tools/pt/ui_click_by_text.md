# ui_click_by_text

Clicar em um elemento de UI nativo correspondendo ao seu texto visível.

## Descrição

Busca na hierarquia de UI atual um elemento cujo texto ou descrição de conteúdo corresponda à string fornecida, depois clica nele. Suporta correspondência exata e parcial de texto.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial do dispositivo opcional |
| text | string | ✓ | Texto a corresponder |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
