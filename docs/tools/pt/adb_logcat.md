# adb_logcat

Visualizar logs brutos do dispositivo Android conectado.

## Descrição

Recupera a saída recente do logcat, opcionalmente filtrada por nível de log, nome do pacote ou uma especificação de filtro do logcat. Quando `packageName` é fornecido e `strict` é `true`, apenas os logs do PID daquele aplicativo são retornados.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| lines | number | | 100 | Número de linhas de log recentes a recuperar |
| filter | string | | — | Especificação de filtro do logcat, ex.: `*:E` para apenas erros, `MyTag:D *:S` para uma tag específica |
| packageName | string | | — | Filtrar logs para um pacote de aplicativo específico |
| strict | boolean | | false | Quando `true` e `packageName` está definido, filtrar exclusivamente pelo PID do aplicativo |
| serial | string | | — | Serial do dispositivo opcional |

## Exemplos de Filtro

| Filtro | Significado |
|--------|---------|
| `*:E` | Apenas nível de erro e acima de qualquer tag |
| `MyTag:D *:S` | Debug de `MyTag`, silenciar todo o resto |
| `ActivityManager:I *:S` | Info apenas do ActivityManager |

## Exemplos

```json
{ "lines": 200, "filter": "*:E" }
```

```json
{
  "packageName": "com.example.app",
  "strict": true,
  "lines": 500
}
```
