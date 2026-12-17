# adb_start_activity

Iniciar uma Activity do Android via `adb shell am start`.

## Descrição

Inicia uma activity usando intents explícitos (componente) ou implícitos (ação/dados). Suporta extras de intent (string, inteiro, booleano), flags de intent e espera até que a activity tenha sido totalmente iniciada.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| action | string |  | Ação do intent, ex.: `android.intent.action.VIEW`. Use sozinho ou junto com `packageName`/`activity`. |
| component | string | ✓ | Nome do componente, ex. 'com.example/.MainActivity' |
| data | string |  | URI de dados do intent, ex.: `https://example.com` ou `package:com.example.app`. |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados. |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
