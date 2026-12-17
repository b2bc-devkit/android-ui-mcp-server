# adb_start_activity

Iniciar uma Activity do Android via `adb shell am start`.

## Descrição

Inicia uma activity usando intents explícitos (componente) ou implícitos (ação/dados). Suporta extras de intent (string, inteiro, booleano), flags de intent e espera até que a activity tenha sido totalmente iniciada.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| packageName | string | (ou action) | Nome do pacote do aplicativo, ex.: `com.example.myapp`. Obrigatório a menos que `action` esteja definido. |
| activity | string | | Nome da classe da activity, ex.: `.MainActivity` ou `com.example.app.MainActivity`. Combinado com `packageName` para formar o componente. |
| action | string | | Ação do intent, ex.: `android.intent.action.VIEW`. Use sozinho ou junto com `packageName`/`activity`. |
| data | string | | URI de dados do intent, ex.: `https://example.com` ou `package:com.example.app`. |
| extras | object | | Pares de chave-valor para passar como extras de string. Números são passados como `--ei`, booleanos como `--ez`. |
| flags | string | | Flags de intent em hexadecimal, ex.: `0x10000000` (FLAG_ACTIVITY_NEW_TASK). |
| waitForLaunch | boolean | | Se `true`, inclui a flag `-W` para que o comando aguarde até que a activity tenha sido totalmente iniciada. |
| serial | string | | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados. |

## Exemplos

Abrir uma activity específica:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

Abrir uma URL:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

Abrir configurações do aplicativo:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

Passar extras:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
