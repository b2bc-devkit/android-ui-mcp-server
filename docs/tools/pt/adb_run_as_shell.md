# adb_run_as_shell

Executar um comando shell no dispositivo usando o `run-as` do Android (contexto de UID do aplicativo).

## Descrição

Executa um comando shell como se fosse executado pelo próprio aplicativo, em seu próprio contexto de UID. Útil para ler arquivos privados do aplicativo, acessar o armazenamento interno do aplicativo ou executar binários embutidos no aplicativo.

> **Nota**: `run-as` funciona apenas para aplicativos depuráveis. Builds de release ou aplicativos do sistema podem rejeitá-lo.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| command | string | ✓ | Comando shell a executar sob o contexto run-as |
| package | string | ✓ | Nome do pacote Android para executar como, ex.: `com.example.myapp` |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "command": "ls files"
}
```
<!-- TOOL_EXAMPLES_END -->
