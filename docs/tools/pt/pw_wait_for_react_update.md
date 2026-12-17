# pw_wait_for_react_update

Aguardar a ocorrência de uma atualização do React Fiber no WebView conectado.

## Descrição

Escuta eventos de commit do React Fiber através do motor de automação injetado. Resolve quando um ciclo de atualização de state/props do React é concluído. Útil para sincronizar a automação com mudanças assíncronas de state do React.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor de destino para observar o texto |
| serial | string |  | — | Serial opcional do dispositivo |
| timeoutMs | number |  | `5000` | Timeout de RPC CDP em milissegundos. Deve ser maior que `timeout` |
<!-- TOOL_PARAMETERS_END -->

## Notas

- `timeoutMs` deve ser sempre maior que `timeout` para evitar timeout do CDP antes do timeout do Playwright
- Útil após disparar ações que causam mudanças assíncronas de state do React (ex.: cliques em botões, chamadas de API)

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
