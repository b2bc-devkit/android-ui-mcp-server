# adb_clear_app_data

Limpar os dados de usuário e cache de um aplicativo usando `adb shell pm clear`.

## Descrição

Equivalente a ir em **Configurações → Aplicativos → [App] → Limpar Armazenamento**. O aplicativo é redefinido ao seu estado de fábrica: todos os arquivos, bancos de dados, SharedPreferences e cache são excluídos. O aplicativo não é desinstalado; permanece instalado sem dados de usuário.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| package | string | ✓ | Nome do pacote do aplicativo a ser limpo, ex.: `com.example.myapp` |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Esta ação é irreversível — todos os dados do aplicativo serão permanentemente excluídos.
- O aplicativo não será interrompido antes da limpeza; o Android trata isso automaticamente.

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
