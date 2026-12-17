# adb_push

Transferir um arquivo da máquina local para o dispositivo Android conectado.

## Descrição

Transfere um arquivo local para o sistema de arquivos do dispositivo usando `adb push`.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Caminho local do arquivo a ser enviado |
| remotePath | string | ✓ | Caminho remoto no dispositivo onde o arquivo deve ser salvo |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
