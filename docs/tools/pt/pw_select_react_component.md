# pw_select_react_component

Selecionar um componente React no WebView usando um seletor react=.

## Descrição

Encontra e seleciona um componente React no WebView conectado usando a sintaxe de seletor `react=` do Playwright. Retorna informações sobre a instância do componente, suas props e nó DOM. Útil como um primeiro passo antes de interagir com elementos específicos do React.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| selector | string | ✓ | Seletor no estilo Playwright |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Nomes de componentes diferenciam maiúsculas de minúsculas
- Filtros de prop (`[prop=value]`) são opcionais
- Use `pw_get_react_tree` primeiro para descobrir nomes de componentes

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
