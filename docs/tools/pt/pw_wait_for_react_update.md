# pw_wait_for_react_update

Aguardar a ocorrência de uma atualização do React Fiber no WebView conectado.

## Descrição

Escuta eventos de commit do React Fiber através do motor de automação injetado. Resolve quando um ciclo de atualização de state/props do React é concluído. Útil para sincronizar a automação com mudanças assíncronas de state do React.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| timeout | number | | — | Tempo máximo em milissegundos para aguardar uma atualização do React Fiber (lado do Playwright) |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos. Deve ser maior que `timeout` |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- `timeoutMs` deve ser sempre maior que `timeout` para evitar timeout do CDP antes do timeout do Playwright
- Útil após disparar ações que causam mudanças assíncronas de state do React (ex.: cliques em botões, chamadas de API)

## Exemplos

```json
{ "timeout": 5000, "timeoutMs": 10000 }
```
