# adb_broadcast_intent

Enviar um broadcast intent do Android via `adb shell am broadcast`.

## Descrição

Envia um broadcast intent para um aplicativo ou para todo o sistema. Útil para disparar eventos do sistema, testar broadcast receivers ou invocar funcionalidades ocultas expostas via intents.

Suporta extras de string, inteiro, booleano e float.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| action | string | ✓ | Ação do intent, ex.: `android.intent.action.BOOT_COMPLETED` |
| extra | string |  | Extra de string opcional no formato 'key=value' (passado via --es) |
| serial | string |  | Serial do dispositivo alvo quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
