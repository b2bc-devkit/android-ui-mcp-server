# pw_get_react_tree

Obter a árvore de componentes React do WebView conectado.

## Descrição

Percorre a árvore React Fiber através do motor de automação Playwright injetado e retorna uma representação JSON da hierarquia de componentes. Útil para inspecionar a estrutura, props e state de componentes React em aplicativos Android híbridos ou baseados em React.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor CSS do elemento a inspecionar |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer que o aplicativo esteja usando React no WebView
- Árvores grandes podem levar mais tempo para serializar — aumente `timeoutMs` conforme necessário
- Use `pw_select_react_component` para então interagir com um componente específico

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
