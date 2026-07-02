# adb_app_logs

Obter logs abrangentes e categorizados de um aplicativo Android.

## Descrição

Recupera logs de múltiplas fontes e os organiza em categorias: logs de aplicativos Java/Kotlin, logs de console JavaScript de WebView/React Native/Capacitor, logs nativos C/C++ NDK, logs do sistema (ActivityManager, PackageManager) e logs de falhas (FATAL EXCEPTIONS, ANR, falhas nativas).

Suporta sondagem incremental (`incrementalMode`) para que você obtenha apenas os logs desde a última chamada — útil para monitoramento contínuo sem entradas duplicadas.

A filtragem de logs usa `adb logcat` com filtragem baseada em PID derivada do nome do pacote, garantindo que apenas os logs do aplicativo alvo sejam retornados.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Nome do pacote do aplicativo, ex.: `com.example.myapp` |
| lines | number | | 200 | Máximo de linhas de log por categoria |
| logLevel | string | | `DEBUG` | Nível mínimo: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Incluir logs de aplicativos Java/Kotlin |
| includeWebViewLogs | boolean | | true | Incluir logs de console JS de WebView/React Native |
| includeNativeLogs | boolean | | true | Incluir logs nativos C/C++ NDK |
| includeSystemLogs | boolean | | true | Incluir logs do sistema relacionados ao aplicativo |
| includeCrashLogs | boolean | | true | Incluir logs de falhas e rastreamentos de pilha |
| since | string | | — | Retornar apenas logs desde este carimbo de data/hora (ex.: `"MM-DD HH:MM:SS.mmm"`, ou relativo como `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Retornar apenas logs desde a última chamada a esta ferramenta para este pacote |
| clearBuffer | boolean | | false | Limpar o buffer do logcat antes da leitura |
| serial | string | | — | Serial do dispositivo alvo quando múltiplos dispositivos estão conectados |

## Notas

- Logs do WebView podem conter entradas duplicadas se tanto `includeWebViewLogs` quanto `includeAppLogs` estiverem ativados.
- `incrementalMode` rastreia o carimbo de data/hora da última sondagem por pacote na memória durante a sessão do servidor MCP.
- Use `since` para consultas históricas únicas; use `incrementalMode` para loops de sondagem repetidos.

## Exemplos

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
