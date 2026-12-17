# adb_get_memory_usage

Obter estatísticas de uso de memória de um aplicativo Android.

## Descrição

Retorna o detalhamento de PSS (Proportional Set Size) incluindo heap nativo, heap Dalvik, gráficos, pilha e memória total. Todos os valores estão em kilobytes.

Usa `adb shell dumpsys meminfo <packageName>` internamente.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| package | string | ✓ | Nome do pacote do aplicativo, ex.: `com.example.myapp` |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
