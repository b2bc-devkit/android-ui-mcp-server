# adb_pull

Transferir um arquivo do dispositivo Android conectado para a máquina local.

## Descrição

Transfere um arquivo do sistema de arquivos do dispositivo para um caminho local usando `adb pull`.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| remotePath | string | ✓ | Caminho no dispositivo, ex.: `/sdcard/DCIM/photo.jpg` |
| localPath | string | ✓ | Caminho local onde o arquivo deve ser salvo |
| serial | string | | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |

## Exemplos

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
