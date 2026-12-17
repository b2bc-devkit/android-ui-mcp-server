# adb_get_app_info

Obter informações detalhadas sobre um aplicativo Android instalado.

## Descrição

Retorna nome da versão, código da versão, caminho de instalação, diretório de dados, APKs divididos e permissões declaradas. Usa `adb shell dumpsys package` e `adb shell pm path` internamente.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Nome do pacote do aplicativo, ex.: `com.example.myapp` |
| serial | string | | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |

## Exemplos

```json
{ "packageName": "com.example.myapp" }
```
