# adb_app_logs

Obter logs abrangentes e categorizados de um aplicativo Android.

## Descrição

Recupera logs de múltiplas fontes e os organiza em categorias: logs de aplicativos Java/Kotlin, logs de console JavaScript de WebView/React Native/Capacitor, logs nativos C/C++ NDK, logs do sistema (ActivityManager, PackageManager) e logs de falhas (FATAL EXCEPTIONS, ANR, falhas nativas).

Suporta sondagem incremental (`incrementalMode`) para que você obtenha apenas os logs desde a última chamada — útil para monitoramento contínuo sem entradas duplicadas.

A filtragem de logs usa `adb logcat` com filtragem baseada em PID derivada do nome do pacote, garantindo que apenas os logs do aplicativo alvo sejam retornados.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| count | number |  | Máximo de linhas de log por categoria |
| package | string | ✓ | Nome do pacote do aplicativo, ex.: `com.example.myapp` |
| serial | string |  | Serial do dispositivo alvo quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Logs do WebView podem conter entradas duplicadas se tanto `includeWebViewLogs` quanto `includeAppLogs` estiverem ativados.
- `incrementalMode` rastreia o carimbo de data/hora da última sondagem por pacote na memória durante a sessão do servidor MCP.
- Use `since` para consultas históricas únicas; use `incrementalMode` para loops de sondagem repetidos.

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
