# pw_select_react_component

Selecionar um componente React no WebView usando um seletor react=.

## Descrição

Encontra e seleciona um componente React no WebView conectado usando a sintaxe de seletor `react=` do Playwright. Retorna informações sobre a instância do componente, suas props e nó DOM. Útil como um primeiro passo antes de interagir com elementos específicos do React.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| query | string | ✓ | — | Consulta de seletor React no formato `react=ComponentName[prop=value]` |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Nomes de componentes diferenciam maiúsculas de minúsculas
- Filtros de prop (`[prop=value]`) são opcionais
- Use `pw_get_react_tree` primeiro para descobrir nomes de componentes

## Exemplos

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
