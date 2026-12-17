# adb_uninstall

Desinstalar um aplicativo do dispositivo Android conectado.

## Descrição

Remove o aplicativo especificado do dispositivo usando `adb uninstall`. Opcionalmente mantém os diretórios de dados e cache do aplicativo após a desinstalação.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| keepData | boolean |  | Manter os diretórios de dados e cache do aplicativo após a desinstalação |
| package | string | ✓ | Nome do pacote do aplicativo a ser desinstalado, ex.: `com.example.app` |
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
