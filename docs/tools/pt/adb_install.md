# adb_install

Instalar um arquivo APK no dispositivo Android conectado.

## Descrição

Instala o APK fornecido usando `adb install`. Suporta reinstalação sobre uma versão existente (mantendo os dados) e concessão automática de todas as permissões de tempo de execução no momento da instalação.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| apkPath | string | ✓ | — | Caminho para o arquivo APK a ser instalado |
| reinstall | boolean | | false | Reinstalar se já estiver instalado (mantém os dados) |
| grantPermissions | boolean | | false | Conceder todas as permissões de tempo de execução durante a instalação |
| serial | string | | — | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |

## Exemplos

```json
{ "apkPath": "/path/to/app-debug.apk" }
```

```json
{
  "apkPath": "/path/to/app-debug.apk",
  "reinstall": true,
  "grantPermissions": true
}
```
