# adb_hot_reload

Recarregar (hot reload) um APK reconstruído, preservando dados e permissões do aplicativo.

## Descrição

Instala o novo APK sobre a instalação existente (mantendo dados e permissões do aplicativo), depois interrompe e reinicia o aplicativo. Isso é mais rápido do que uma reinstalação completa e evita perder dados do usuário ou ter que conceder permissões novamente.

A ferramenta armazena em cache o último `apkPath` e `packageName` usados na memória durante a sessão do servidor MCP. Em chamadas repetidas dentro da mesma sessão, você pode omitir ambos e os valores em cache serão reutilizados — basta chamar `adb_hot_reload` sem argumentos após a primeira chamada.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| apkPath | string |  | Local path to the rebuilt APK. Optional after the first call — the last used path per package is cached for the server session |
| package | string |  | Nome do pacote do aplicativo. Obrigatório na primeira chamada; armazenado em cache para chamadas subsequentes. |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Se o aplicativo ainda não foi instalado, a ferramenta faz uma instalação nova.
- O cache dura apenas durante a sessão atual do servidor MCP; reinicie o servidor para redefinir.

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
