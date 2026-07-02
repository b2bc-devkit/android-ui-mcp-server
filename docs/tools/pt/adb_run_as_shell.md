# adb_run_as_shell

Executar um comando shell no dispositivo usando o `run-as` do Android (contexto de UID do aplicativo).

## Descrição

Executa um comando shell como se fosse executado pelo próprio aplicativo, em seu próprio contexto de UID. Útil para ler arquivos privados do aplicativo, acessar o armazenamento interno do aplicativo ou executar binários embutidos no aplicativo.

> **Nota**: `run-as` funciona apenas para aplicativos depuráveis. Builds de release ou aplicativos do sistema podem rejeitá-lo.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Nome do pacote Android para executar como, ex.: `com.example.myapp` |
| command | string | ✓ | Comando shell a executar sob o contexto run-as |
| serial | string | | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |

## Exemplos

```json
{
  "packageName": "com.example.myapp",
  "command": "ls /data/user/0/com.example.myapp/files"
}
```

```json
{
  "packageName": "com.example.myapp",
  "command": "cat /data/user/0/com.example.myapp/shared_prefs/settings.xml"
}
```
