# adb_uninstall

Desinstalar um aplicativo do dispositivo Android conectado.

## Descrição

Remove o aplicativo especificado do dispositivo usando `adb uninstall`. Opcionalmente mantém os diretórios de dados e cache do aplicativo após a desinstalação.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Nome do pacote do aplicativo a ser desinstalado, ex.: `com.example.app` |
| keepData | boolean | | false | Manter os diretórios de dados e cache do aplicativo após a desinstalação |
| serial | string | | — | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |

## Exemplos

```json
{ "packageName": "com.example.app" }
```

```json
{ "packageName": "com.example.app", "keepData": true }
```
