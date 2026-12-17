# adb_broadcast_intent

Enviar um broadcast intent do Android via `adb shell am broadcast`.

## Descrição

Envia um broadcast intent para um aplicativo ou para todo o sistema. Útil para disparar eventos do sistema, testar broadcast receivers ou invocar funcionalidades ocultas expostas via intents.

Suporta extras de string, inteiro, booleano e float.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | Ação do intent, ex.: `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | Pacote alvo para restringir o broadcast |
| component | string | | — | Componente explícito, ex.: `com.example.app/.MyReceiver` |
| extras | object | | — | Extras de chave-valor (strings, números, booleanos) |
| serial | string | | — | Serial do dispositivo alvo quando múltiplos dispositivos estão conectados |

## Exemplos

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
