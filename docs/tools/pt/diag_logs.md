# diag_logs

Lê os registros de diagnóstico internos do servidor MCP — o mesmo fluxo exibido no painel Diagnóstico da interface administrativa.

## Descrição

Retorna as linhas recentes do buffer circular interno do servidor (até 1000 linhas são retidas). É a saída de execução do próprio servidor: pareamento sem fio e descoberta mDNS, saúde e reinícios do servidor adb, ciclo de vida da pré-visualização scrcpy e do UIAutomator2, rastreamento de emuladores, conexões de clientes MCP e rastreamento de chamadas de ferramentas.

Use esta ferramenta para diagnosticar o próprio servidor — por que um pareamento falhou, se um dispositivo foi descoberto, o que aconteceu durante uma chamada de ferramenta. Para registros **do dispositivo Android** use `adb_logcat` ou `adb_app_logs`.

Cada linha é autodescritiva na forma `[<timestamp rfc3339>] [<NÍVEL>] <mensagem>`, onde o texto da mensagem geralmente começa com uma tag de componente entre colchetes como `[ADB]`, `[DAEMON]`, `[SCRCPY]`, `[UIA2]`, `[EMULATOR]`, `[NET]` ou `[MCP]`. Algumas linhas de status (progresso do assistente, ecos de terminal) não têm prefixo de tempo/nível e são tratadas como nível `info` com o componente `other`.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| component | string |  | Filtro de tag de componente canônica (minúsculas, ex.: `adb`, `daemon`, `scrcpy`, `uia2`, `emulator`, `net`, `diagnostics`; use `other` para linhas sem tag) |
| count | number |  | Número de linhas correspondentes mais recentes a retornar (máx. 1000) |
| level | string |  | Severidade mínima: `trace`, `debug`, `info`, `warn` ou `error`. `warn` retorna avisos e erros; `error` retorna apenas erros |
| search | string |  | Filtro de substring sem distinção de maiúsculas sobre a linha bruta (ex.: um serial de dispositivo, um endpoint IP, `track-devices`) |
<!-- TOOL_PARAMETERS_END -->

## Campos do resultado

| Campo | Descrição |
|-------|-------------|
| lines | As linhas de log correspondentes, da mais antiga à mais recente |
| count | Quantas linhas foram retornadas |
| matched | Total de linhas correspondentes aos filtros antes do truncamento em `count` |
| bufferLines | Total de linhas atualmente retidas no buffer do servidor |
| components | Lista ordenada das tags de componente presentes no buffer — auxílio de descoberta para o filtro `component` |

## Exemplos

```json
{ "count": 200, "level": "warn" }
```

```json
{ "component": "adb", "level": "error", "count": 50 }
```

```json
{ "search": "emulator-5554", "count": 100 }
```
