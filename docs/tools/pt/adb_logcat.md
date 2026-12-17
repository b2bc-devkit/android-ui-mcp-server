# adb_logcat

Visualizar logs brutos do dispositivo Android conectado.

## Descrição

Recupera a saída recente do logcat, opcionalmente filtrada por nível de log, nome do pacote ou uma especificação de filtro do logcat. Quando `packageName` é fornecido e `strict` é `true`, apenas os logs do PID daquele aplicativo são retornados.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| count | number |  | Número de linhas de log recentes a recuperar |
| filter | string |  | Especificação de filtro do logcat, ex.: `*:E` para apenas erros, `MyTag:D *:S` para uma tag específica |
| serial | string |  | Serial do dispositivo opcional |
<!-- TOOL_PARAMETERS_END -->

## Exemplos de Filtro

| Filtro | Significado |
|--------|---------|
| `*:E` | Apenas nível de erro e acima de qualquer tag |
| `MyTag:D *:S` | Debug de `MyTag`, silenciar todo o resto |
| `ActivityManager:I *:S` | Info apenas do ActivityManager |

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "count": 100,
  "filter": "*:E"
}
```
<!-- TOOL_EXAMPLES_END -->
