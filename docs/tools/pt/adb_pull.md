# adb_pull

Transferir um arquivo do dispositivo Android conectado para a máquina local.

## Descrição

Transfere um arquivo do sistema de arquivos do dispositivo para um caminho local usando `adb pull`.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Caminho local onde o arquivo deve ser salvo |
| remotePath | string | ✓ | Caminho no dispositivo, ex.: `/sdcard/DCIM/photo.jpg` |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
