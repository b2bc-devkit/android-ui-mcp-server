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

**Backend 100% Rust.** Cada ferramenta é um struct que implementa a trait `McpTool` (veja `crates/mcp-server/src/tools/mcp_tool.rs`), seguindo a convenção: **um struct = um arquivo**, nome do arquivo = nome da ferramenta (snake_case), ex. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # Trait comum
├── registry.rs           # Registro central de todas as ferramentas
├── adb/                  # 22 ferramentas ADB
├── ui/                   # 32 ferramentas UI
└── pw/                   # 28 ferramentas Playwright/WebView
```

O binário do servidor (`android-mcp-server`) inicia tanto o transporte stdio do MCP (para agentes de IA) quanto um servidor HTTP de admin UI (axum + Socket.io) concorrentemente.

### Admin UI e i18n

A interface web (painel administrativo) está em `ui/src/`. É um frontend React 19 servido pelo servidor HTTP em Rust.

```
ui/src/
├── App.tsx               # Componente raiz — conecta hooks e componentes
├── types.ts              # Tipos compartilhados (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacionalização (12 idiomas)
│   ├── index.ts          #   Agregador de bundles, t(), detectLocale()
│   ├── types.ts          #   Tipos Locale, LocaleOption
│   └── ui/               #   Strings de UI (~160 chaves × 12 idiomas, en = fonte da verdade)
├── hooks/                # Hooks do React (cada estado/lógica em um arquivo separado)
├── components/           # Componentes de UI (um arquivo = um componente)
└── utils/                # Funções auxiliares puras (sem dependência do React)
```

### App desktop Tauri

O painel administrativo roda em um app desktop **Tauri** (substitui o antigo app Electron). O app Tauri inicia o servidor HTTP em uma tarefa em background e abre uma janela WebView. Clientes de IA fazem spawn do binário `android-mcp-server` diretamente para o transporte stdio.

## Build

```
npm run build         # vite build (UI) + biome:check (lint) + trivy:scan (gates bloqueantes)
npm run build:ui      # apenas builda o bundle da admin UI
npm run build:rust    # cargo build --release -p mcp-server (backend Rust)
npm run build:tauri   # cargo build --release -p android-ui-mcp-server-app (app Tauri)
npm run dev           # executa o servidor em modo dev (cargo run -p mcp-server)
npm start             # mesmo que dev (cargo run -p mcp-server)
```

## Testes

```
cargo test -p mcp-server    # testes unitários Rust
cargo test -p mcp-common    # testes do crate compartilhado
cargo clippy -p mcp-server  # lint (gates pedantic/nursery)
```

Veja [AGENTS.md](AGENTS.md) para detalhes.

## Segurança (scan de CVE do Trivy)

O projeto usa [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) para executar o scanner de vulnerabilidades [Trivy](https://aquasecurity.github.io/trivy/) da Aqua Security. `trivy-scan` faz o download do binário oficial do Trivy para o seu SO/CPU no primeiro uso, verifica sua checksum SHA-256 e o coloca em cache no diretório de cache do usuário. Não é necessária instalação manual.

```
npm run trivy:scan  # scan HIGH/CRITICAL (saída em tabela); configurado via trivy.yaml
```

No CI (`.github/workflows/ci.yml`), o job `test` executa o build completo do Wireit incluindo `trivy:scan` como gate bloqueante, mais `cargo check` e `cargo clippy`. Um job `security-reports` separado gera relatórios JSON + HTML como artefatos.

## Bibliotecas e ferramentas

O projeto é construído sobre uma cadeia de ferramentas moderna. Principais bibliotecas e ferramentas:

| Ferramenta | Versão | Função |
|------------|---------|--------|
| [Rust](https://www.rust-lang.org/) | stable | Servidor backend (82 ferramentas MCP, HTTP, stdio, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Apenas frontend UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler da admin UI |
| [Biome](https://biomejs.dev/) | 2.x | Lint + formatação (substitui ESLint/Prettier, regras `all` + nursery) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Orquestrador de build com cache (conecta os passos do `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Scan de CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Shell desktop para o painel de administração (substitui Electron) |

Os passos de build (`vite`, `biome:check`, `trivy:scan`) estão conectados via Wireit e executados como um único `npm run build` com cache. O Rust é verificado via `cargo check` e `cargo clippy`.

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
