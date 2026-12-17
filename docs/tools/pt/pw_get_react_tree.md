# pw_get_react_tree

Obter a árvore de componentes React do WebView conectado.

## Descrição

Percorre a árvore React Fiber através do motor de automação Playwright injetado e retorna uma representação JSON da hierarquia de componentes. Útil para inspecionar a estrutura, props e state de componentes React em aplicativos Android híbridos ou baseados em React.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| maxDepth | number | | — | Profundidade máxima da árvore de componentes a percorrer |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos. Aumente para árvores grandes ou WebViews lentos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Requer que o aplicativo esteja usando React no WebView
- Árvores grandes podem levar mais tempo para serializar — aumente `timeoutMs` conforme necessário
- Use `pw_select_react_component` para então interagir com um componente específico

## Exemplos

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 10, "timeoutMs": 60000 }
```
