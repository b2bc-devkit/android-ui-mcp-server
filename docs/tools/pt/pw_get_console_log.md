# pw_get_console_log

Recuperar entradas de log de console capturadas do WebView conectado.

## Descrição

Retorna entradas de log de console que foram capturadas do WebView conectado desde a última conexão ou limpeza do buffer. As entradas incluem nível de log, mensagem, carimbo de data/hora e localização de origem quando disponível.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| limit | number | | 100 | Número máximo de entradas a retornar (mais recentes) |
| level | string | | — | Filtrar por nível de log (`log`, `info`, `warn`, `error`, `debug`). Retorna todos os níveis se omitido |
| packageName | string | | — | Nome do pacote opcional (reservado para uso futuro) |

## Notas

- A captura de logs começa quando uma conexão WebView é estabelecida
- Use `pw_clear_console_log` para redefinir o buffer
- O buffer é limpo automaticamente ao desconectar

## Exemplos

```json
{ "limit": 50 }
```

```json
{ "level": "error", "limit": 20 }
```
