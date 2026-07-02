# adb_hot_reload

Recarregar (hot reload) um APK reconstruído, preservando dados e permissões do aplicativo.

## Descrição

Instala o novo APK sobre a instalação existente (mantendo dados e permissões do aplicativo), depois interrompe e reinicia o aplicativo. Isso é mais rápido do que uma reinstalação completa e evita perder dados do usuário ou ter que conceder permissões novamente.

A ferramenta armazena em cache o último `apkPath` e `packageName` usados na memória durante a sessão do servidor MCP. Em chamadas repetidas dentro da mesma sessão, você pode omitir ambos e os valores em cache serão reutilizados — basta chamar `adb_hot_reload` sem argumentos após a primeira chamada.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| apkPath | string | (primeira chamada) | Caminho para o arquivo APK reconstruído. Opcional se fornecido anteriormente — o último caminho usado é armazenado em cache automaticamente. |
| packageName | string | (primeira chamada) | Nome do pacote do aplicativo. Obrigatório na primeira chamada; armazenado em cache para chamadas subsequentes. |
| serial | string | | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |

## Notas

- Se o aplicativo ainda não foi instalado, a ferramenta faz uma instalação nova.
- O cache dura apenas durante a sessão atual do servidor MCP; reinicie o servidor para redefinir.

## Exemplos

Primeira chamada:
```json
{
  "apkPath": "/path/to/app/build/outputs/apk/debug/app-debug.apk",
  "packageName": "com.example.myapp"
}
```

Chamadas subsequentes — reexecuta com o caminho em cache:
```json
{}
```
