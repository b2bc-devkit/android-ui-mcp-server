# pw_clear_console_log

Limpar o buffer de logs de console capturado para o WebView conectado.

## Descrição

Redefine o buffer de logs de console na memória que acumula entradas do WebView conectado. Após a limpeza, `pw_get_console_log` retornará apenas entradas registradas após esta chamada.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

```json
{}
```
