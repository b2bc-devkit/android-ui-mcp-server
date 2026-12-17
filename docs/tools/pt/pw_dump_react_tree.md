# pw_dump_react_tree

Alias para o despejo da árvore do React com rootSelector/maxDepth/includeProps opcionais. Retorna um resumo legível da árvore.

## Descrição

Despeja a árvore de componentes do React como um resumo de texto legível. Delega para `pw_get_react_tree` e renderiza o resultado com props opcionais. Útil para compreender a hierarquia de componentes de um WebView baseado em React sem inspecionar manualmente os fibers.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| rootSelector | string | | — | Seletor raiz opcional (atualmente informativo; a travessia começa a partir das raízes do React detectadas) |
| maxDepth | number | | 10 | Profundidade máxima de travessia |
| includeProps | string[] | | — | Lista opcional de nomes de props para incluir na saída de texto |
| timeoutMs | number | | 30000 | Tempo limite RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Use `maxDepth` para limitar a profundidade de travessia em árvores grandes
- Use `includeProps` para exibir valores de props específicas na saída

## Exemplos

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 20, "includeProps": ["onClick", "disabled"] }
```
