# adb_install

Instalar um arquivo APK no dispositivo Android conectado.

## Descrição

Instala o APK fornecido usando `adb install`. Suporta reinstalação sobre uma versão existente (mantendo os dados) e concessão automática de todas as permissões de tempo de execução no momento da instalação.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| apkPath | string | ✓ | Caminho para o arquivo APK a ser instalado |
| replace | boolean |  | Reinstalar se já estiver instalado (mantém os dados) |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "apkPath": "/path/to/app-debug.apk"
}
```
<!-- TOOL_EXAMPLES_END -->
