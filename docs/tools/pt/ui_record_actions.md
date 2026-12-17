# ui_record_actions

Iniciar ou parar a gravação de eventos de interação de UI no dispositivo.

## Descrição

Inicia uma sessão de gravação que captura interações de UI iniciadas pelo usuário (toques, deslizes, pressionamentos de tecla, entrada de texto) do fluxo de eventos do dispositivo. A gravação pode então ser reproduzida com `ui_play_actions`.

Interações físicas são capturadas via `getevent`, então eventos iniciados por ferramentas ADB durante a gravação também são capturados.

### Ações

| Ação | Descrição |
|------|-----------|
| `start` | Iniciar uma nova sessão de gravação |
| `stop` | Encerrar a sessão de gravação ativa e retornar as ações gravadas |
| `status` | Verificar se uma gravação está atualmente ativa |

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
