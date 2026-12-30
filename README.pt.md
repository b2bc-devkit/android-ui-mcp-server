# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | **[Português](README.pt.md)** | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

Servidor MCP para Android para automação de dispositivos Android via ADB e UIAutomator2.

Ele fornece **83 ferramentas MCP** em quatro categorias:

| Categoria | Prefixo | Quantidade | Descrição |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | Comunicação com dispositivos via ADB (shell, install, screenshot, logcat, port forwarding, WiFi, etc.) |
| UI | `ui_*` | 32 | Automação de UI via UIAutomator2 (click, swipe, getTree, OCR, image matching, clipboard, etc.) |
| Playwright | `pw_*` | 28 | Automação de WebView via Chrome DevTools Protocol (click, eval, React tree, scroll, etc.) |
| Diagnostics | `diag_*` | 1 | Autodiagnóstico do servidor MCP (leitura dos registros internos do servidor — o mesmo fluxo do painel Diagnóstico) |

## Arquitetura

**Backend 100% Rust.** Cada ferramenta é um struct que implementa a trait `McpTool` (veja `crates/mcp-server/src/tools/registry.rs`), seguindo a convenção: **um struct = um arquivo**, nome do arquivo = nome da ferramenta (snake_case), ex. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── registry.rs           # Registro central de todas as ferramentas
├── adb/                  # 22 ferramentas ADB
├── ui/                   # 32 ferramentas UI
└── pw/                   # 28 ferramentas Playwright/WebView
```

A aplicação é um **aplicativo de desktop nativo Tauri v2** — um único processo que possui todo o estado do backend (listener MCP, ADB, cache do emulador, scrcpy, diagnósticos, registro de ferramentas). Clientes de IA iniciam um pequeno binário `android-mcp-proxy` que faz a ponte stdio ↔ TCP localhost autenticado para o host Tauri. O frontend React se comunica com o backend exclusivamente via IPC nativa do Tauri (`invoke` + `Channel<UiEvent>`) — sem servidor HTTP, sem Socket.IO, sem WebSocket do navegador.

### Admin UI e i18n

A interface web (painel administrativo) está em `ui/src/`. É um frontend React 19 carregado pelo WebView do Tauri e se comunica com o backend Rust via IPC nativa.

```
ui/src/
├── App.tsx               # Componente raiz — conecta hooks e componentes
├── nativeClient.ts       # Single import point for @tauri-apps/api (invoke + Channel)
├── types.ts              # Tipos compartilhados (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacionalização (12 idiomas)
│   ├── index.ts          #   Agregador de bundles, t(), detectLocale()
│   ├── types.ts          #   Tipos Locale, LocaleOption
│   └── ui/               #   Strings de UI (~430 chaves × 12 idiomas, en = fonte da verdade)
├── hooks/                # Hooks do React (cada estado/lógica em um arquivo separado)
│   └── useUiEvents.ts      #   Subscribes to Channel<UiEvent> + gap detection → resync
├── components/           # Componentes de UI (um arquivo = um componente)
│   └── LivePreviewSection.tsx # Native Channel<Vec<u8>> live preview (no WebSocket)
└── utils/                # Funções auxiliares puras (sem dependência do React)
```

### App desktop Tauri

O painel administrativo roda em um app desktop **Tauri v2**. O app Tauri É o backend — ele inicia o listener TCP do MCP, possui todo o estado compartilhado (`AppRuntime`) e serve o frontend React através do WebView nativo do Tauri. Clientes de IA iniciam `android-mcp-proxy` (uma pequena ponte stdio ↔ TCP) que se conecta ao listener MCP do app Tauri via TCP localhost autenticado. Veja [ARCHITECTURE.md](ARCHITECTURE.md) para detalhes.

## Instalação

### macOS (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # opcional: arranque automático ao iniciar sessão
```

A fórmula instala a aplicação da bandeja `android-ui-mcp-server` e a ponte
MCP `android-mcp-proxy` como simples binários universais — não existe um
bundle `.app`. A distribuição evita deliberadamente casks: o Homebrew
propaga os atributos de quarentena do macOS para os executáveis instalados
através de casks, o que fazia com que os binários não assinados ficassem
bloqueados quando eram iniciados diretamente (incluindo
`android-mcp-proxy` iniciado por clientes de IA). Os binários instalados
através da fórmula não ficam em quarentena. Está a migrar do cask
descontinuado? Execute primeiro
`brew uninstall --cask android-ui-mcp-server` e, depois, instale a fórmula
como indicado acima.

**Permissão de Rede Local.** A depuração sem fio precisa de acesso à LAN, e o macOS atribui cada conexão — incluindo as do servidor ADB que o aplicativo gera — à identidade do aplicativo. O binário carrega sua identidade de bundle embutida no executável, portanto na primeira vez em que toca a rede o macOS pode exibir o aviso “gostaria de acessar dispositivos na sua rede local”. Aprove uma vez; a permissão é vinculada ao identificador de bundle e sobrevive a atualizações do gerenciador de pacotes. Se o aviso foi descartado ou negado, o emparelhamento e a conexão falham silenciosamente com “No route to host” — reative o aplicativo em Ajustes do Sistema → Privacidade e Segurança → Rede Local.

### Windows (Scoop)

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

O pacote instala `android-ui-mcp-server.exe` e `android-mcp-proxy.exe`
lado a lado e cria um atalho no menu Iniciar para a aplicação da bandeja.
Requer o WebView2 Runtime, que está pré-instalado no Windows 11 e na
maioria dos sistemas Windows 10 atualizados.
A primeira conexão de um cliente MCP inicia automaticamente o aplicativo da bandeja se ele ainda não estiver em execução; o atalho do menu Iniciar só é necessário para abrir o painel manualmente.
O pacote está indexado no [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false).

### Linux (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # opcional: arranque automático ao iniciar sessão
```

A mesma fórmula do Homebrew atende macOS e Linux. Os binários vinculam as
bibliotecas GTK/WebKit do sistema, portanto instale-as primeiro com o
gerenciador de pacotes da sua distribuição — Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, Fedora:
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`. No Linux,
`brew services` registra uma unidade de usuário do systemd.

## Atualizações e desinstalação

A aplicação mantém-se atualizada através do gestor de pacotes que a
instalou. A barra superior mostra a versão instalada como um pequeno chip;
passar o cursor sobre ele revela os detalhes da atualização. Quando uma
nova versão é publicada, a aplicação descarrega a atualização e prepara-a
em segundo plano, e o chip transforma-se no botão
**Reiniciar para atualizar**.

- **macOS/Linux:** a verificação atualiza o tap do Homebrew e executa `brew upgrade`
  enquanto a aplicação continua em execução, pelo que o reinício com a nova
  versão é instantâneo.
- **Windows:** o Scoop recusa-se a atualizar uma aplicação cujos processos
  ainda estão ativos, pelo que a atualização é aplicada por um processo
  auxiliar independente enquanto a aplicação reinicia — o primeiro arranque
  após uma atualização pode demorar um pouco mais.

O mesmo popover também oferece **Desinstalar** após uma confirmação. A
aplicação sai e um processo auxiliar independente remove-a por completo:
no macOS/Linux, primeiro interrompe o serviço do Homebrew para que o gerenciador de serviços (launchd/systemd) não
consiga relançar a aplicação que está a sair e depois desinstala a fórmula;
no Windows, aguarda que a aplicação saia, termina os processos
`android-mcp-proxy` remanescentes e executa `scoop uninstall`. Em ambos os
casos, o diretório de dados da aplicação também é removido. As entradas de
configuração que outras aplicações (clientes MCP) criaram para
`android-mcp-proxy` permanecem intactas, porque pertencem a essas
aplicações.

## Servidor UiAutomator2 persistente

Para cada dispositivo conectado, o backend mantém um [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server) (v10.6.6) persistente sob instrumentação. As ferramentas `ui_*` (árvore de UI, ações tap/swipe, capturas de ecrã) são servidas por ele enquanto estiver em execução e recorrem de forma transparente a comandos `adb shell` simples caso contrário.

- Os dois APKs do servidor são descarregados uma única vez do GitHub Releases para `~/.android-mcp-server/`, verificados contra resumos SHA-256 fixados (tal como o JAR do servidor scrcpy) e instalados apenas quando ausentes ou desatualizados.
- O estado por dispositivo (`stopped / installing / starting / running / error / disabled`), a versão do servidor e a porta local de forward são apresentados na UI de administração — nos widgets do cabeçalho **Dispositivos conectados** (ao lado dos widgets de ADB e scrcpy) e nos detalhes de cada sessão.
- A funcionalidade pode ser alternada em tempo de execução (interruptor global / reinício por dispositivo no popover do widget) ou desativada no arranque via `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1`.

## Pré-visualização ao vivo (scrcpy)

A UI de administração pode espelhar o ecrã de um dispositivo com o protocolo scrcpy v3.1: o JAR do servidor é enviado por sessão e transmite H.264 (até 768 px / 30 fps / 4 Mbps) através de um túnel ADB reverse, descodificado no frontend com WebCodecs (`@yume-chan/scrcpy-decoder-webcodecs`). A entrada táctil é injetada de volta pelo socket de controlo do scrcpy. O estado de transmissão por dispositivo é mostrado no widget scrcpy do cabeçalho **Dispositivos conectados**.

## Build

Todos os gates de build e qualidade são conectados via [Wireit](https://github.com/google/wireit) (orquestrador de build incremental do Google) com cache por hash de conteúdo — re-executar `npm run build` pula qualquer passo cujas entradas não mudaram.

```
npm run verify             # verificação COMPLETA (cacheado pelo Wireit):
                            #   gates de qualidade (build) + builds de release (rust, tauri)
npm run build              # apenas gates de qualidade:
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # apenas builda o bundle da admin UI (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (backend Rust)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (app Tauri)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### Gates de qualidade, profiling e análise Rust

```
npm run setup:rust-tools   # bootstrap multiplataforma — instala todas as ferramentas abaixo
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, toolchains nightly para dylint/miri)

# Gates bloqueantes (executados por `npm run build` via Wireit):
npm run cargo:fmt          # cargo fmt --check (formatação)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (advisories, bans, licenses, sources)
npm run cargo:machete      # cargo machete (dependências não utilizadas)

# Gates apenas nightly (workflow de CI separado rust-analysis.yml):
npm run cargo:dylint       # lints customizados da empresa (nightly-2026-10-15)
npm run cargo:miri         # detecção de memory-safety / UB (nightly)
npm run cargo:nightly      # ambos: cargo:dylint + cargo:miri (cacheado pelo Wireit)

# Benchmarks (sob demanda):
npm run bench              # benchmarks de CPU com criterion
npm run bench:callgrind    # benchmarks de contagem de instruções com gungraun (Callgrind)

# Profiling (sob demanda):
npm run profile:flamegraph # flamegraph de CPU
npm run profile:samply     # profiler de amostragem de CPU
npm run profile:dhat       # profiling de heap (feature dhat-heap)
```

## Testes

```
cargo test -p mcp-server    # testes unitários Rust
npm run test:e2e            # build:rust (Wireit) + testes e2e Playwright
cargo run -p mcp-server --example uia2_live
                            # verificação UiAutomator2 end-to-end ao vivo num
                            # dispositivo/emulador ligado (serial como primeiro argumento)
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # verificação ao vivo do emparelhamento de Wireless debugging num
                            # dispositivo real; a caixa com o código de seis dígitos tem de estar aberta
```

Veja [AGENTS.md](AGENTS.md) para detalhes.

## Segurança (scan de CVE do Trivy)

O projeto usa [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) para executar o
scanner de vulnerabilidades [Trivy](https://aquasecurity.github.io/trivy/) da Aqua Security.
`trivy-scan` faz o download do binário oficial do Trivy para o seu SO/CPU no primeiro uso, verifica sua
checksum SHA-256 e o coloca em cache no diretório de cache do usuário. Não é necessária instalação manual.

```
npm run trivy:scan  # scan HIGH/CRITICAL (saída em tabela); configurado via trivy.yaml
```

No CI (`.github/workflows/ci.yml`), o job `test` executa o build completo do Wireit incluindo `trivy:scan` como
gate bloqueante, mais `cargo fmt --check`, `cargo clippy`, `cargo deny check`, `cargo machete` e `cargo test`.
Um job `security-reports` separado gera relatórios JSON + HTML como artefatos.

## Bibliotecas e ferramentas

O projeto é construído sobre uma cadeia de ferramentas moderna e consciente da CPU. Principais bibliotecas e ferramentas:

| Ferramenta | Versão | Função |
|------------|---------|--------|
| [Rust](https://www.rust-lang.org/) | stable | Backend (83 ferramentas MCP, host Tauri, proxy, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Apenas frontend UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler da admin UI |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Orquestrador de build com cache (conecta todos os passos do `npm run build` / `verify`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Scan de CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Shell desktop para o painel de administração (substitui Electron) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | Auditoria de dependências / licenças / segurança (gate Wireit) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | Detecção de dependências não utilizadas (gate Wireit) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | Lints customizados da empresa (`tools/dylint/company_lints`, nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | Detecção de memory-safety / UB para código `unsafe` (nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | Benchmarks de CPU + detecção de regressão |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | Benchmarks de contagem de instruções (determinísticos, sem ruído) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | Profiling de CPU (visualização flamegraph) |
| [samply](https://github.com/mstange/samply) | 0.13.x | Profiler de amostragem de CPU |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | Profiling de heap + análise de sites de alocação |


## Configuração de WiFi na inicialização

- O wizard interativo de configuração WiFi está disponível no painel de administração (Tauri app).
- O pareamento e a conexão são realizados através do wizard na UI — não são necessárias variáveis de ambiente.

Veja [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) para detalhes.

## Seleção de dispositivo (`serial`)

Ferramentas que executam comandos em um dispositivo suportam um campo `serial` opcional.

### Comportamento

- se você fornecer `serial` → o comando tem como alvo o dispositivo especificado,
- se você omitir `serial` e houver exatamente 1 `device` → o servidor o seleciona automaticamente,
- se você omitir `serial` e houver mais de 1 `device` → o servidor retorna um erro claro com uma lista de seriais e um exemplo.

Exemplo de erro:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

Executa um comando no contexto de UID do aplicativo via `run-as`.

### Parâmetros

- `packageName` (obrigatório) — ex. `com.example.myapp`
- `command` (obrigatório) — comando shell executado sob `run-as`
- `serial` (opcional) — dispositivo alvo

### Exemplo de uso

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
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

A documentação detalhada de cada ferramenta (parâmetros, exemplos) é incorporada diretamente no binário em tempo de compilação (`include_dir!` / `include_str!` em `src-tauri/src/embedded.rs`). Os arquivos fonte estão em `docs/tools/` e disponíveis em 12 idiomas:

- `docs/tools/en/` — English (source of truth, fallback)
- `docs/tools/ar/` — Arabic
- `docs/tools/de/` — German
- `docs/tools/es/` — Spanish
- `docs/tools/fr/` — French
- `docs/tools/hi/` — Hindi
- `docs/tools/ja/` — Japanese
- `docs/tools/ko/` — Korean
- `docs/tools/pl/` — Polish
- `docs/tools/pt/` — Portuguese
- `docs/tools/ru/` — Russian
- `docs/tools/zh/` — Chinese

Quando a documentação localizada não está disponível, a ferramenta recorre automaticamente ao inglês.

## CI

`.github/workflows/ci.yml` é executado em push/PR para `main` (com
filtragem por caminhos) e também pode ser acionado manualmente:
- **Job `test`** — `ubuntu-latest`: `npm ci`, `npm run build` (gates de
  qualidade do Wireit), `cargo fmt --check`, `cargo clippy`,
  `cargo deny check`, `cargo machete` e uma execução instrumentada de
  `cargo nextest` utilizada tanto para o gate de testes como para o gate
  que exige 100% de cobertura de linhas; `macos-latest` junta-se à matriz
  nas tags de versão
- **Job `test-windows`** — `windows-2025-vs2026`: os mesmos gates,
  ignorado quando o diff não pode afetar o Windows (sem alterações em
  `src-tauri/`, em arquivos de Cargo ou no workflow)
- **Job `security-reports`** — `ubuntu-latest`: gate bloqueante de scan
  de CVE do Trivy, além de relatórios JSON + HTML como artefatos

Uma falha em qualquer job pesado cancela toda a execução para que os
outros jobs parem imediatamente em vez de desperdiçar minutos.
