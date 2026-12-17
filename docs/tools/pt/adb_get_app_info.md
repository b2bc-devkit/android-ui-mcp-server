# adb_get_app_info

Obter informações detalhadas sobre um aplicativo Android instalado.

## Descrição

Retorna nome da versão, código da versão, caminho de instalação, diretório de dados, APKs divididos e permissões declaradas. Usa `adb shell dumpsys package` e `adb shell pm path` internamente.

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
