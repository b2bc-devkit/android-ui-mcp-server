# adb_shell

Executar um comando shell no dispositivo Android conectado.

## Descrição

Executa um comando shell arbitrário via `adb shell` e retorna sua saída. Pode ser usado para consultar o estado do dispositivo, gerenciar pacotes, inspecionar o sistema de arquivos e mais.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| command | string | ✓ | O comando shell a executar |
| runAs | string |  | Nome de pacote opcional para executar o comando no contexto `run-as <package>` |
| serial | string |  | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |
| timeoutMs | number |  | Dica de tempo limite opcional em milissegundos |
<!-- TOOL_PARAMETERS_END -->

## Comandos Comuns

| Comando | Descrição |
|---------|-------------|
| `pm list packages` | Listar todos os pacotes instalados |
| `pm list packages -3` | Listar apenas pacotes de terceiros |
| `dumpsys battery` | Estado da bateria |
| `getprop ro.build.version.release` | Versão do Android |
| `settings get global airplane_mode_on` | Obter uma configuração global |
| `input keyevent 26` | Pressionar o botão de energia |

## Exemplos

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
