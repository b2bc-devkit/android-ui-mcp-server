# pw_dump_react_tree

Alias para o despejo da árvore do React com rootSelector/maxDepth/includeProps opcionais. Retorna um resumo legível da árvore.

## Descrição

Despeja a árvore de componentes do React como um resumo de texto legível. Delega para `pw_get_react_tree` e renderiza o resultado com props opcionais. Útil para compreender a hierarquia de componentes de um WebView baseado em React sem inspecionar manualmente os fibers.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string |  | Seletor CSS do elemento raiz (opcional — padrão: body do documento) |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Use `maxDepth` para limitar a profundidade de travessia em árvores grandes
- Use `includeProps` para exibir valores de props específicas na saída

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
