# pw_get_console_log

Recuperar entradas de log de console capturadas do WebView conectado.

## Descrição

Retorna entradas de log de console que foram capturadas do WebView conectado desde a última conexão ou limpeza do buffer. As entradas incluem nível de log, mensagem, carimbo de data/hora e localização de origem quando disponível.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- A captura de logs começa quando uma conexão WebView é estabelecida
- Use `pw_clear_console_log` para redefinir o buffer
- O buffer é limpo automaticamente ao desconectar

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
