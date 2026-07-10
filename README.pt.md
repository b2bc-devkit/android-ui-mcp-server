# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | **[Português](README.pt.md)** | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

Servidor MCP para Android para automação de dispositivos Android via ADB e UIAutomator2.

Ele fornece **82 ferramentas MCP** em três categorias:

| Categoria | Prefixo | Quantidade | Descrição |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | Comunicação com dispositivos via ADB (shell, install, screenshot, logcat, port forwarding, WiFi, etc.) |
| UI | `ui_*` | 32 | Automação de UI via UIAutomator2 (click, swipe, getTree, OCR, image matching, clipboard, etc.) |
| Playwright | `pw_*` | 28 | Automação de WebView via Chrome DevTools Protocol (click, eval, React tree, scroll, etc.) |

## Arquitetura

Cada ferramenta é implementada como uma classe que implementa a interface `McpTool` (veja `src/tools/McpTool.ts`), seguindo uma convenção no estilo Java: **uma classe = um arquivo**, nome do arquivo = nome da classe (PascalCase), ex. `DevicesTool.ts` → `adb_devices`.

```
src/tools/
├── McpTool.ts            # Interface comum
├── registry.ts           # Registro central de todas as ferramentas
├── invocationContext.ts  # Contexto AsyncLocalStorage para logging
├── toolProgress.ts       # Relatório de progresso
├── adb/                  # 22 ferramentas ADB
├── ui/                   # 32 ferramentas UI
└── pw/                   # 28 ferramentas Playwright/WebView
```

### Admin UI e i18n

A interface web (painel administrativo) está em `ui/src/`. Ela foi reconstruída em uma
arquitetura modular React 19 — cada componente, hook e util é um arquivo separado
com JSDoc.

```
ui/src/
├── App.tsx               # Componente raiz — conecta hooks e componentes (~600 linhas)
├── types.ts              # Tipos compartilhados (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacionalização (12 idiomas)
│   ├── index.ts          #   Agregador de bundles, t(), detectLocale()
│   ├── types.ts          #   Tipos Locale, LocaleOption
│   └── ui/               #   Strings de UI (~160 chaves × 12 idiomas, en = fonte da verdade)
├── hooks/                # Hooks do React (cada estado/lógica em um arquivo separado)
│   ├── useSocket.ts      #   Conexão Socket.io + eventos diagnostic-snapshot/log
│   ├── useBootstrap.ts   #   Busca inicial /bootstrap (TanStack Query)
│   ├── useWizard.ts      #   Estado do wizard + handlers de API (transport, pairing, connect)
│   ├── useSessions.ts    #   Gerenciamento de sessões (disconnect, reconnect, quick-reconnect)
│   ├── useConsole.ts     #   Auto-scroll do console + ref do SimpleBar
│   ├── useConnectLookup.ts # Animação de fade do alerta de connect-lookup
│   └── useTools.ts       #   Expansão de ferramentas + busca de docs MD
├── components/           # Componentes de UI (um arquivo = um componente)
│   ├── Header.tsx        #   Cabeçalho (logo, ADB, idioma, tema, pin)
│   ├── InfoSection.tsx   #   Banner de status/informações
│   ├── SessionsList.tsx  #   Sessões ativas + quick reconnect
│   ├── Wizard.tsx        #   Wizard de pareamento em 4 etapas (USB/WiFi/QR/Manual/Connect)
│   ├── AgentsList.tsx    #   Agentes de IA com badges
│   ├── ToolProgress.tsx  #   Histórico de chamadas com barras de progresso
│   ├── ToolsList.tsx     #   Lista de ferramentas com docs MD e histórico
│   └── Diagnostics.tsx   #   Painel de diagnósticos (console, fase, socket, logs)
└── utils/                # Funções auxiliares puras (sem dependência do React)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

O bundle em inglês (`i18n/ui/en.ts`) é a fonte da verdade para as chaves de UI — outros
idiomas herdam chaves ausentes de `en` em tempo de execução. As chaves são type-safe
(`UiStrings = typeof en`), então um erro de digitação em uma chave é detectado pelo `tsc`
em tempo de compilação.

### Electron

O painel administrativo roda em um aplicativo **Electron** dedicado (v43) em vez do
navegador padrão do sistema. O servidor MCP é o processo principal — após a inicialização
e seleção de uma porta HTTP, ele inicia o processo Electron como um child desanexado
(`stdio: 'ignore'`), que lê a porta de um arquivo temporário e carrega
`http://127.0.0.1:{port}/`. Isso mantém o stdio do servidor conectado ao agente de IA
(protocolo MCP), enquanto o Electron roda independentemente como a janela de UI.

Quando o Electron não está disponível (ex. CI, ambientes headless), o servidor
abre automaticamente o navegador padrão como fallback.

```
electron/
└── launcher.cjs        # Processo principal do Electron — único ponto de entrada, inicia servidor + abre dashboard
```

## Build

```
npm run build         # vite build (UI) + tsc (servidor) + knip + trivy:scan (gates bloqueantes)
npm run build:ui      # apenas builda o bundle da admin UI
npm run build:full    # build (mesmo que build, mantido para compatibilidade retroativa)
npm run knip          # scan de código morto autônomo (knip)
npm run dev           # executa o servidor em modo dev (tsx, auto-inicia Electron)
npm start             # executa o servidor compilado (node dist/index.js, auto-inicia Electron)
npm run electron      # executa o Electron autônomo (conecta a um servidor já em execução)
```

## Testes

```
npm test             # suite completa (vitest run); e2e é pulado sem MCP_TEST_SERIAL
npm run test:watch   # modo watch
npm run test:coverage
npm run test:emulator  # inicia um emulador AVD e executa os testes completos (e2e + test agent)
npm run test:device    # seleciona um dispositivo real e executa os testes completos
```

Veja [AGENTS.md](AGENTS.md) para detalhes.

## Segurança (scan de CVE do Trivy)

O projeto usa [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) para executar o scanner de vulnerabilidades [Trivy](https://aquasecurity.github.io/trivy/) da Aqua Security. `trivy-scan` faz o download do binário oficial do Trivy para o seu SO/CPU no primeiro uso, verifica sua checksum SHA-256 e o coloca em cache no diretório de cache do usuário. Não é necessária instalação manual.

Existe uma única tarefa `npm run trivy:scan`, configurada via `trivy.yaml`.

```
npm run trivy:scan  # scan HIGH/CRITICAL (saída em tabela); configurado via trivy.yaml
```

No CI (`.github/workflows/ci.yml`), o job `test` executa o build completo do Wireit incluindo `trivy:scan` como gate bloqueante, e um job `security-reports` separado gera relatórios JSON + HTML como artefatos.

## Análise de código morto (Knip)

O projeto usa [Knip](https://knip.dev/) para detectar arquivos, exports, dependências e tipos não utilizados.
O Knip é uma **etapa bloqueante** no `npm run build` (após o `tsc`), então qualquer código morto falhará o build
tanto localmente quanto no CI.

```
npm run knip              # scan autônomo (exit code 1 se encontrar problemas)
npx knip --no-exit-code   # relatório sem exit code
```

A configuração está em `knip.json`. Entry points: `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(o knip detecta automaticamente `src/index.ts` e `ui/src/main.tsx` a partir de `package.json`/`tsconfig.json`).

## Bibliotecas e ferramentas

O projeto é construído sobre uma cadeia de ferramentas moderna e otimizada para CPU. Principais bibliotecas e ferramentas:

| Ferramenta | Versão | Função |
|------------|---------|--------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Servidor + UI com segurança de tipos (modo strict) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler do painel de administração (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | Runner de testes (unitários + contrato + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + formatação (substitui ESLint/Prettier, regras `all` + nursery) |
| [Knip](https://knip.dev/) | 6.x | Análise de código morto (etapa de build bloqueante) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Orquestrador de build com cache (conecta os passos do `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Scan de CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Electron](https://www.electronjs.org/) | 43.x | Shell desktop para o painel de administração |

Todos os passos do build (`tsc`, `vite`, `knip`, `biome:check`, `trivy:scan`)
estão conectados via Wireit e executados como um único `npm run build` com cache e execução paralela.

## Configuração de WiFi na inicialização

- Por padrão, o wizard interativo de WiFi **sempre executa** na inicialização do MCP e abre a Web UI em um navegador.
- Você pode desativá-lo explicitamente com `ADB_WIFI_STARTUP_PROMPT=0` (ou `false` / `no` / `off`).
- Quando o wizard está desativado (`ADB_WIFI_STARTUP_PROMPT=0`), o servidor pode usar variáveis de ambiente (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) sem abrir a UI.

Veja [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) para detalhes.

## Seleção de dispositivo (`serial`)

Ferramentas que executam comandos em um dispositivo suportam um campo `serial` opcional.

### Comportamento

- se você fornecer `serial` → o comando tem como alvo o dispositivo especificado,
- se você omitir `serial` e houver exatamente 1 `device` → o servidor o seleciona automaticamente,
- se você omitir `serial` e houver mais de 1 `device` → o servidor retorna um erro claro com uma lista de seriais e um exemplo.

Exemplo de erro:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

Executa um comando no contexto de UID do aplicativo via `run-as`.

### Parâmetros

- `packageName` (obrigatório) — ex. `com.mparted`
- `command` (obrigatório) — comando shell executado sob `run-as`
- `serial` (opcional) — dispositivo alvo

### Exemplo de uso

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
}
```

### Requisitos do `run-as`

- o app deve estar instalado,
- o app deve suportar `run-as` (debuggable),
- o comando é executado via `sh -c` (suporta redirecionamentos, `;`, `|`, etc.).

## Ferramentas WebView e Playwright/React (`pw_*`)

As ferramentas Playwright/React para WebView operam em uma conexão CDP ativa.

### Tratamento de conexão

- se não houver conexão ativa e exatamente **1** WebView for detectada → a conexão é estabelecida automaticamente,
- se **mais de 1** WebView for detectada → você deve especificar `packageName` (funciona em todas as ferramentas `pw_*`, ex. `pw_getReactTree`, `pw_click`) ou usar manualmente `ui_webview` com o comando `connect`,
- se nenhuma WebView for detectada → certifique-se de que a tela do WebView está visível e `webContentsDebuggingEnabled=true`.

### Invocações `pw_*` paralelas

- requisições `pw_*` são serializadas por sessão de controller para evitar corridas de RPC em chamadas paralelas (ex. `pw_eval` + `pw_getReactTree`).
- O tempo de espera do slot da fila pode ser alterado via `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (padrão `20000`).

### Cenário de smoke test (WebView + `pw_*`)

A sequência a seguir permite verificar rapidamente se o canal CDP e as ferramentas `pw_*` funcionam corretamente.

1) Listar WebViews disponíveis

```json
{
	"command": "list"
}
```

2) (Opcional) conexão explícita quando múltiplas WebViews estão presentes

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) Teste simples de JS no WebView

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) Teste de React tree

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Nota: `pw_getReactTree` agora tem um preflight rápido. Quando o WebView atual não tem React hook (`__REACT_DEVTOOLS_GLOBAL_HOOK__`), a ferramenta retorna imediatamente uma estrutura vazia e um `warning` em vez de esperar pelo timeout completo do RPC.

Resultado esperado:
- nenhum erro `Not connected to any WebView`,
- uma resposta correta para `pw_eval`,
- uma árvore retornada (ou uma mensagem controlada se a tela não for um app React).

Em uma falha de `connect`, a resposta agora inclui:
- `error` com o motivo específico (`Reason: ...`),
- `details` (incluindo `packageName`, `socketName`, uma dica de diagnóstico).

## Documentação de ferramentas

A documentação detalhada de cada ferramenta (parâmetros, exemplos) está no diretório `docs/tools/`:

- `docs/tools/ar/` — documentação em árabe
- `docs/tools/de/` — documentação em alemão

## CI

`.github/workflows/ci.yml` é executado em push/PR para `main`, tanto em `ubuntu-latest` quanto em `windows-latest`:
- `npm ci && npm run build && npm run test:coverage`
- Um job `security-scan` separado executa o scan de CVE do Trivy (HIGH/CRITICAL, `--ignore-unfixed`)
