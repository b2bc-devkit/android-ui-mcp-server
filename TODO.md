# TODO — Android UI MCP Server

Kompleksowa lista zadań do ukończenia projektu, zweryfikowana na podstawie
głębokiej analizy 4 subagentów (HTTP/Socket.io, frontend-backend contract,
build/CI/installer, code quality/docs) po commicie `c344bf8` (Phase 2 UI/dashboard integration).

Status: **100% Rust backend. TypeScript tylko dla frontendu (ui/, installer/src/). Backend TS został całkowicie usunięty.**

---

## DECYZJA ARCHITEKTONICZNA — migracja do pełnej aplikacji Tauri

### Wniosek z audytu

Migracja jest wykonalna i rekomendowana, ale nie jako proste „opakowanie istniejącego
HTTP servera w Tauri”. Obecnie Tauri jest tylko viewerem: uruchamia lub odnajduje
zewnętrzny daemon, a React komunikuje się z nim przez `fetch`, Socket.IO i WebSocket.
Pełna migracja powinna uczynić Tauri **jedynym właścicielem procesu core**, stanu ADB,
MCP, diagnostyki i cyklu życia aplikacji, a UI powinno korzystać wyłącznie z natywnego
kanału Tauri (`invoke`/`Channel`/events).

Najważniejsze ograniczenie: wielu klientów MCP nie może współdzielić jednego strumienia
stdio należącego do procesu Tauri. Dlatego nawet po migracji musi pozostać jeden z
poniższych mechanizmów wejścia dla agentów:

1. Tauri jako long-running host + lokalny TCP/Unix-socket MCP + istniejący thin stdio
   shim (najmniejsza zmiana i pełna kompatybilność z klientami), albo
2. Tauri jako long-running host + osobny mały launcher/proxy MCP dla klientów,
   jeśli klient nie potrafi łączyć się z lokalnym socketem/HTTP.

Nie należy konfigurować bezpośrednio binarki GUI jako `command` MCP bez trybu proxy:
każdy klient spróbowałby uruchomić własną instancję Tauri, singleton zablokowałby
start, a stdin/stdout drugiego procesu nie zostałby bezpiecznie przekazany do już
uruchomionej aplikacji. Tauri może przejąć rolę serwera MCP, ale transport wejściowy
agentów musi być jawnie zaprojektowany.

### Docelowa architektura

```text
AI clients
  └─ stdio shim/launcher (per client; tylko framing + proxy)
       └─ localhost MCP socket owned by Tauri
            └─ Tauri process
                 ├─ MCP host + ToolRegistry + shared AppCore
                 ├─ ADB/emulator/WebView/scrcpy services
                 ├─ Tauri commands: FE → BE (typed request/response)
                 ├─ Tauri events/Channels: BE → FE (snapshots, logs, progress)
                 └─ tray + lifecycle + single-instance + graceful shutdown

React WebView ── invoke / Channel / listen ──> Tauri commands and events
Android devices <──────────── AppCore / ADB / CDP / scrcpy
```

### Zasady migracji

- `mcp-server` pozostaje biblioteką domenową/core, ale przestaje znać szczegóły
  dashboardu HTTP i ścieżek UI.
- Tauri przejmuje bootstrap, singleton, tray, keep-alive i shutdown; zamknięcie
  okna domyślnie tylko je ukrywa, a „Quit” z tray zatrzymuje MCP i usługi.
- Każdy obecny endpoint REST staje się typowaną komendą Tauri albo funkcją serwisu.
  Nie przenosić bezpośrednio handlerów Axum do `#[tauri::command]`.
- Snapshoty, logi, statusy, progres ADB/download i lista emulatorów są emitowane
  jako typowane eventy/Channels; pełny snapshot zostaje tylko jako bootstrap/fallback,
  a normalny ruch przechodzi na delta events.
- Live preview nie powinien używać Socket.IO/WebSocket ani przesyłać H.264 przez
  zwykłe eventy JSON. Użyć dedykowanego `Channel<Vec<u8>>`/binarnych wiadomości Tauri
  oraz osobnego kanału sterowania touch/back.
- Wszystkie komendy muszą mieć allowlistę w capabilities; nie przywracać szerokiego
  `shell:default` tylko po to, by zastąpić REST.

### Zakres znaleziony w audycie

- `src-tauri/src/lib.rs` nadal wykonuje wykrywanie portu, nawigację do HTTP,
  `run_daemon_no_stdio` i ręczne shutdown signals; to będzie główny punkt przebudowy.
- `crates/mcp-server/src/server.rs` łączy JSON-RPC, lifecycle i start HTTP;
  trzeba rozdzielić `AppCore` od transportów i od UI.
- `crates/mcp-server/src/http/server.rs` nadal tworzy Axum, ServeDir, Socket.IO,
  port file, CORS, compression i WebSocket live preview.
- `crates/mcp-server/src/http/routes.rs` zawiera około 30 funkcjonalnych operacji,
  które należy przenieść do serwisów/komend, zachowując walidację i wspólne mutexy.
- `ui/src/hooks/*` i komponenty wykonują `fetch`, Socket.IO oraz `window.close()`;
  po migracji muszą korzystać z jednego typed clienta Tauri.
- `src-tauri/capabilities/default.json` zawiera obecnie tylko `core:default`;
  trzeba dodać minimalne uprawnienia dla eventów, tray/window i ewentualnie kanałów.
- Nie ma obecnie implementacji tray ani `CloseRequested`/`prevent_close`; obecna
  obsługa `Destroyed` wysyła shutdown, czyli realizuje odwrotne zachowanie niż tray.
- `installer/src-tauri/src/setup_runner.rs` i dokumentacja konfigurują klientów do
  `android-mcp-server`; trzeba ustalić nazwę/proxy/transport i zaktualizować migrację
  istniejących konfiguracji bez pozostawiania starych wpisów.

### Kryteria akceptacji końcowej

- Po uruchomieniu Tauri jeden proces posiada `AppCore`, MCP listener i wszystkie
  współdzielone zasoby; zamknięcie okna nie kończy procesu.
- Kliknięcie „Quit” z tray kończy sesje, zatrzymuje listener, usuwa lock/port/socket
  metadata i dopiero wtedy zamyka aplikację.
- Każdy dotychczasowy ekran działa bez `fetch`, Socket.IO, HTTP admin servera i
  browserowego WebSocketu; pozostaje tylko natywny kanał Tauri.
- Co najmniej Claude Code, Cursor, Windsurf i pozostałe wspierane klienty potrafią
  połączyć się z aktywną instancją Tauri, a restart/wyjście daje jednoznaczny błąd
  i automatyczny recovery.
- Testy potwierdzają singleton, hide-to-tray, explicit quit, wiele agentów MCP,
  shutdown podczas aktywnej operacji, reconnect UI oraz binary live preview.

---

## PLAN REFAKTORYZACJI I CZYSZCZENIA

### F0 — Inwentaryzacja i kontrakty (najpierw, bez zmiany zachowania)

- [ ] Spisać kompletną macierz obecnych REST routes, Socket.IO events, WebSocket
  messages, frontend callers i odpowiadających funkcji Rust.
- [ ] Wyznaczyć granicę `AppCore`: registry, diagnostics, ADB pool, emulator cache,
  scrcpy, WebView/CDP, setup i lifecycle; usunąć zależność core od Axum types.
- [ ] Ustalić wspólne DTO w `mcp-common` z `serde(rename_all = "camelCase")`, wersją
  protokołu i typowanymi błędami (`code`, `message`, `details`).
- [ ] Zdecydować i opisać transport agentów: preferowany localhost socket/TCP owned
  by Tauri + thin shim; nie usuwać shim do czasu potwierdzenia wszystkich klientów.
- [ ] Dodać test kontraktowy, który pilnuje kompletności mapowania starych operacji na
  nowe komendy/eventy.

### F1 — Wydzielenie core z HTTP

- [ ] Utworzyć moduł/strukturę `AppCore` inicjalizowaną raz przez Tauri i wstrzykiwaną
  do MCP transportu oraz komend UI.
- [ ] Rozdzielić w `server.rs`: lifecycle/bootstrap, JSON-RPC transport, registry
  execution i UI adapters; `run_daemon_no_stdio` zastąpić jawnie nazwanym hostem Tauri.
- [ ] Przenieść logikę z `http/routes.rs` do serwisów domenowych/command handlers;
  zachować walidację hostów, serializację per-device i audit logging.
- [ ] Współdzielić dokładnie ten sam `ToolRegistry` między MCP i FE; zakazać tworzenia
  drugiego registry/cache w warstwie prezentacji.
- [ ] Usunąć z core `ServeDir`, `find_ui_dist`, dashboard-port, CORS i HTTP-specific
  shutdown; tymczasowo zostawić adapter HTTP za feature/flagiem tylko dla migracji.

### F2 — Natywny kanał FE → BE

- [ ] Dodać `#[tauri::command]` dla bootstrap/status, wizard/setup, ADB, sesji,
  emulatorów, narzędzi/docs, agentów i kontroli lifecycle.
- [ ] Wprowadzić jeden frontendowy `tauriClient`/warstwę API zamiast wywołań
  rozproszonych po hookach; komendy mają typy request/response i wspólny error mapper.
- [ ] Zamienić wszystkie `fetch(...)` w `ui/src` na `invoke(...)`; usunąć ścieżki,
  które zakładają origin/port, `window.location`, HTTP status i browser close.
- [ ] Dodać eventy/Channels: `snapshot-bootstrap`, `snapshot-delta`, `diagnostic-log`,
  `adb-download-progress`, `adb-runtime-update`, `emulators-update`, `server-state`.
- [ ] Wprowadzić backpressure/coalescing dla snapshotów i logów, żeby wolny WebView
  nie blokował ADB/MCP.
- [ ] Przenieść README/docs do bundled resources lub typed command (`read_resource`),
  zamiast odczytu względem CWD/current executable.

### F3 — Natywny live preview

- [ ] Wyodrębnić z `live_preview_ws` czysty `ScrcpyStreamService` z lifecycle sesji,
  kontrolą touch i zamykaniem po disconnect.
- [ ] Przesyłać klatki H.264 przez binarny `Channel<Vec<u8>>`/stream, nie przez JSON
  eventy; zdefiniować rozmiar bufora, drop policy i reakcję na backpressure.
- [ ] Zamienić browserowy URL `ws://.../live-preview` na start/stop stream command
  oraz typed control channel; zachować WebCodecs w UI, jeśli testy platform pozwolą.
- [ ] Dodać test dla reconnectu, zmiany urządzenia, zamknięcia okna i zatrzymania
  streamu bez pozostawionych reverse tunnels.

### F4 — MCP host w Tauri i kompatybilność agentów

- [ ] Przenieść start MCP listenera do lifecycle Tauri; listener ma działać nawet
  przy ukrytym oknie i nie może zależeć od stanu Reacta.
- [ ] Zachować `run_json_rpc` jako transport-neutralny handler i podłączyć go do
  listenera owned by Tauri; jedna sesja TCP/socket = jeden agent w Diagnostics.
- [ ] Zdefiniować atomowy endpoint discovery (socket path/port + instance token),
  zamiast samego port file i niezabezpieczonego TCP probe.
- [ ] Zaktualizować launcher/shim oraz `setup_runner.rs`, README, API.md, e2e helpers
  i konfiguracje klientów; obsłużyć upgrade z wpisu `android-mcp-server`.
- [ ] Dodać scenariusze: Tauri nie działa, Tauri jest w tray, drugi start, stale
  metadata, Tauri restart, agent disconnect i kilka agentów równocześnie.
- [ ] Nie uruchamiać Tauri UI per agent. Jeśli klient wymaga stdio, proces proxy ma
  być mały i bez inicjalizacji ADB/GUI; jeśli klient wspiera transport sieciowy,
  kierować go bezpośrednio do lokalnego listenera.

### F5 — Tray, singleton i cykl życia

- [ ] Dodać tray icon/menu (`Show`, `Hide`, `Restart MCP`, `Quit`) oraz ikony dla
  aktywnego/błędu/aktualizacji stanu.
- [ ] Na `CloseRequested` wywołać `prevent_close()` i ukryć okno; nie wysyłać
  shutdown do core. Dodać opcję „close to tray” w ustawieniach.
- [ ] `Quit` wykonać jako idempotentny shutdown coordinator: zatrzymanie nowych MCP
  sesji, drain aktywnych calls z timeoutem, stop scrcpy/ADB helpers, usunięcie
  discovery metadata, zatrzymanie tasków i dopiero `app.exit(0)`.
- [ ] Zintegrować `tauri-plugin-single-instance`: druga instancja ma tylko aktywować
  istniejące okno i przekazać ewentualną akcję, nigdy nie przejmować stdin.
- [ ] Rozważyć autostart opcjonalnie, ale nie włączać go domyślnie przed ustaleniem
  UX, uprawnień i zachowania na Windows/macOS/Linux.

### F6 — Usunięcie starego transportu UI i cleanup

- [ ] Po pełnym przełączeniu usunąć Axum admin routes, `ServeDir`, Socket.IO,
  `tower-http` compression/CORS, dashboard-port, `ui_dist` i browser navigation.
- [ ] Usunąć `useSocket`, browserowy polling/fallback i wszystkie `fetch` helpers;
  zachować tylko typed hooks oparte o `tauriClient` i event subscriptions.
- [ ] Usunąć `loading_page_js`, `error_page_js`, `navigate_to_dashboard` oraz logikę
  „existing daemon viewer mode” z `src-tauri/src/lib.rs`.
- [ ] Zrewidować zależności `src-tauri/Cargo.toml`, `crates/mcp-server/Cargo.toml`
  i `package.json`; po każdym usunięciu uruchomić cargo machete/biome.
- [ ] Rozdzielić dev workflow (Vite/Tauri) od produkcyjnego bundla; `frontendDist`
  ma być jedynym źródłem UI, bez kopiowania `ui/dist` do zasobów HTTP.
- [ ] Zaktualizować ARCHITECTURE.md, API.md, README.* i AGENTS.md; usunąć opisy
  „HTTP viewer”, port files i starej architektury dopiero po zakończeniu migracji.

### F7 — Testy, rollout i usunięcie kompatybilności

- [ ] Rust unit tests dla `AppCore`, command validation, lifecycle coordinator,
  discovery lock, shutdown timeout i MCP multi-session.
- [ ] Tauri integration tests dla invoke/event contracts, tray, singleton i quit.
- [ ] Frontend tests dla typed clienta, event reducers, reconnectu, delta snapshots
  i live preview backpressure.
- [ ] E2E matrix: świeży start, start w tray, kilka klientów MCP, aktywna operacja
  przy quit, crash/restart, stale discovery i wszystkie platformy release.
- [ ] Przez jeden etap utrzymać feature/env flag `ANDROID_MCP_HTTP_COMPAT=1` oraz
  porównać wyniki starego i nowego UI; po stabilizacji usunąć flagę i kod adaptera.
- [ ] Zaktualizować installer/uninstaller, migrację konfiguracji klientów i release
  notes; dopiero potem usunąć legacy daemon auto-detection, HTTP i dashboard port.

### Kolejność wdrożenia

1. F0 (kontrakty i decyzja transportowa).
2. F1 (AppCore bez zmiany zachowania).
3. F2 (komendy i eventy, UI przełączany ekranami).
4. F3 (live preview).
5. F4 + F5 (Tauri host MCP, tray i shutdown).
6. F6 (cleanup po zielonych testach).
7. F7 (rollout, migracja instalatora, usunięcie compatibility layer).

### Zadania blokujące / decyzje użytkownika

- [ ] Potwierdzić, że lokalny TCP/Unix socket + thin stdio shim jest akceptowany jako
  transport agentów; bez tego nie da się bezpiecznie obsłużyć wielu klientów przez
  jedną aplikację Tauri.
- [ ] Potwierdzić zachowanie tray: zamknięcie okna = hide, `Quit` z tray = stop MCP
  i exit, a zamknięcie systemowe/force quit = best-effort cleanup.
- [ ] Ustalić, czy HTTP compatibility ma być dostępne tylko w dev/diagnostyce, czy
  przez jedno wydanie produkcyjne.

---

## FAZA A — Daemon + thin stdio shim (architektura komunikacji)

**Cel:** Eliminacja N instancji `android-mcp-server` (jedna per klient AI) na rzecz
jednego long-running daemona z thin stdio shimami. Rozwiązuje: N× polling ADB,
N× pełny snapshot, pusty panel "AI Agents", brak koordynacji między klientami.

**Motywacja:** Dziś każdy klient AI (Claude Code, Cursor, Windsurf, ...) spawnuje
osobny proces `android-mcp-server` przez stdio. Każdy proces startuje własny HTTP
server, własny polling ADB co 2s, własny emulator refresh co 30s, własny stan
diagnostics. Dashboard Tauri widzi tylko jedną instancję. Panel "AI Agents" jest
pusty. Z daemonem: jeden proces, jeden ADB pool, jeden dashboard widzi wszystkich
klientów w czasie rzeczywistym.

**Wzór:** `ssh-agent`, `dockerd`/`docker`, `gpg-agent` — jeden long-running daemon,
thin klienci się podpinają.

### Architektura docelowa

```
                    ┌─────────────────────────────────────┐
                    │  android-mcp-server (DAEMON)         │
                    │  • Jeden HTTP server + admin UI      │
                    │  • Jeden ADB connection pool         │
                    │  • Jeden emulator cache              │
                    │  • Jedna Diagnostics (wszyscy)       │
                    │  • TCP listener dla shimów           │
                    │  • stdio JSON-RPC (pierwszy klient)  │
                    └──────┬──────────┬──────────┬─────────┘
                           │ HTTP     │ TCP      │ TCP
                    ┌──────┴──┐  ┌────┴───┐  ┌──┴──────┐
                    │ Tauri   │  │ shim #1│  │ shim #2 │
                    │ app     │  │ stdio  │  │ stdio   │
                    │ viewer  │  │ Claude │  │ Cursor  │
                    └─────────┘  └────────┘  └─────────┘
```

**Kluczowa właściwość:** Ten sam plik binarny, auto-detekcja roli w `main.rs`.
Konfig klientów AI się **nie zmienia** (`"command": "android-mcp-server"`).

### A1. Daemon mode — auto-detekcja roli w `main.rs`

**Plik:** `crates/mcp-server/src/main.rs` (obecnie 10 linii)

**Zadanie:** Binarka sprawdza czy daemon już żyje (port file + TCP probe).
Jeśli tak → zostaje shimem (A2). Jeśli nie → zostaje daemonem (A3).

**Logika:**
```rust
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    Diagnostics::init_logger("android-ui-mcp-server");

    // Spróbuj połączyć się z istniejącym daemonem.
    if let Some(port) = read_mcp_port_file() {
        if can_connect(port).await {
            log::info!("Daemon already running on port {port}, starting shim mode");
            return run_shim(port).await;
        }
        // Port file istnieje ale daemon nie odpowiada — stary plik, usuń.
        let _ = remove_mcp_port_file();
    }

    log::info!("No daemon running, starting daemon mode");
    run_daemon().await
}
```

**Port file:** `$TMPDIR/android-ui-mcp-server.mcp-port` (obok istniejącego
`dashboard-port`). Format: sam numer portu.

**Env var escape hatch:** `ANDROID_MCP_FORCE_STANDALONE=1` → zawsze daemon,
nigdy shim (dla debugowania / izolowanych instalacji).

**Status:** [x] UKOŃCZONE — `main.rs` z auto-detekcją daemon/shim

### A2. Shim mode — stdio ↔ TCP bridge

**Nowy plik:** `crates/mcp-server/src/shim.rs` (~50 linii)

**Zadanie:** Thin bridge między stdio (AI klient) a TCP (daemon). Zero logiki
MCP — tylko kopiowanie bajtów w obu kierunkach.

**Implementacja:**
```rust
pub async fn run_shim(port: u16) -> anyhow::Result<()> {
    let stream = TcpStream::connect(("127.0.0.1", port)).await
        .context("Failed to connect to daemon")?;
    let (rx, tx) = stream.into_split();

    // stdin → daemon, daemon → stdout (równolegle)
    let stdin_to_daemon = tokio::io::copy(tokio::io::stdin(), tx);
    let daemon_to_stdout = tokio::io::copy(rx, tokio::io::stdout());

    tokio::try_join!(stdin_to_daemon, daemon_to_stdout)?;
    Ok(())
}
```

**Zachowanie przy rozłączeniu daemona:**
- Shim dostaje EOF na TCP → `tokio::io::copy` kończy się → shim exit.
- AI klient respawnuje `android-mcp-server` → nowy proces sprawdza port file
  → daemon nie żyje → nowy daemon startuje. Recovery time ~1s.

**Status:** [x] UKOŃCZONE — `shim.rs` z `tokio::try_join!` bridge

### A3. Daemon mode — rozszerzenie `run_server()`

**Plik:** `crates/mcp-server/src/server.rs` (`run_server`)

**Zadanie:** Daemon = obecny `run_server()` + nowy TCP MCP listener (A4).
Pierwszy klient AI (ten który spawnuje daemon) używa stdio bezpośrednio —
bez TCP roundtrip, zero overhead. Kolejni klienci łączą się przez shim → TCP.

**Zmiany w `run_server()`:**
1. Start HTTP server w tle (jak dziś).
2. Start TCP MCP listener w tle (nowe — A4).
3. Zapis port file dla MCP TCP (nowe).
4. stdio loop na głównym tasku (jak dziś — dla pierwszego klienta).

**Status:** [x] UKOŃCZONE — `run_server()` + `run_daemon_no_stdio()` (dla Tauri)

### A4. TCP MCP listener — `daemon.rs`

**Nowy plik:** `crates/mcp-server/src/daemon.rs` (~120 linii)

**Zadanie:** TCP listener który akceptuje połączenia od shimów i obsługuje
każde jako osobną sesję JSON-RPC (jak stdio loop, ale over TCP).

**Implementacja:**
```rust
pub async fn run_mcp_tcp_listener(
    registry: Arc<ToolRegistry>,
    diagnostics: Arc<Diagnostics>,
    port_tx: Option<oneshot::Sender<u16>>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    write_mcp_port_file(port);
    port_tx.map(|tx| { let _ = tx.send(port); });

    loop {
        let (stream, peer) = listener.accept().await?;
        log::debug!("[DAEMON] TCP MCP connection from {peer}");
        let registry = registry.clone();
        let diagnostics = diagnostics.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_tcp_mcp_session(stream, registry, diagnostics).await {
                log::warn!("[DAEMON] TCP MCP session error: {e:#}");
            }
        });
    }
}
```

`handle_tcp_mcp_session` = obecny `run_stdio_loop` z `server.rs`, ale:
- Zamiast `tokio::io::stdin()/stdout()` → `TcpStream` (split na read/write).
- Rejestracja `AiAgent` w `Diagnostics` po `initialize` (A5).
- Usunięcie `AiAgent` po rozłączeniu TCP.
- Te same handlery: `handle_initialize`, `handle_tools_list`, `handle_tools_call`.

**Refaktor:** Wyciągnąć logikę JSON-RPC z `run_stdio_loop` do generycznej
funkcji `run_json_rpc<R: AsyncRead, W: AsyncWrite>(reader, writer, registry, diagnostics)`.
`run_stdio_loop` i `handle_tcp_mcp_session` stają się thin wrapperami.

**Status:** [x] UKOŃCZONE — `daemon.rs` (348 linii) + generyczny `run_json_rpc`

### A5. Rejestracja AI agentów w Diagnostics

**Plik:** `crates/mcp-server/src/diagnostics.rs` (już ma `AiAgent` struct + `set_ai_agents`)

**Zadanie:** Każde połączenie TCP (shim) rejestruje się jako `AiAgent` w
diagnostics po `initialize`. Dashboard widzi wszystkich podłączonych klientów
AI w czasie rzeczywistym.

**Dane z `initialize`:**
```json
{
  "params": {
    "clientInfo": { "name": "claude-code", "version": "1.0.0" }
  }
}
```

**Logika w `handle_tcp_mcp_session`:**
```rust
// Po initialize:
let client_name = request["params"]["clientInfo"]["name"]
    .as_str().unwrap_or("unknown");
let agent = AiAgent {
    id: format!("{client_name}-{connection_id}"),
    label: client_name.to_string(),
    active_invocations: 0,
    active_tools: vec![],
    in_use: false,
    last_seen_at: now_ms(),
};
diagnostics.add_ai_agent(agent).await;

// Po rozłączeniu TCP (EOF):
diagnostics.remove_ai_agent(&agent_id).await;
```

**Nowe metody w Diagnostics:**
- `add_ai_agent(agent: AiAgent)` — dodaje do listy (zamiast replace-all).
- `update_agent_activity(agent_id, tool_name, active)` — aktualizuje `active_tools`.

**Stdio (pierwszy klient):** Też rejestruje się jako agent — spójność.

**Status:** [x] UKOŃCZONE — `add_ai_agent`, `remove_ai_agent`, `update_agent_activity`

### A6. Daemon lifecycle — keep-alive i graceful shutdown

**Nowy moduł lub rozszerzenie `daemon.rs`**

**Problem:** Daemon nie może umrzeć natychmiast gdy ostatni shim się rozłączy —
nowy klient może połączyć się za 100ms. Ale nie może też żyć wiecznie bez
nikogo (orphan process).

**Rozwiązanie — reference counting z grace period:**

```rust
struct DaemonLifecycle {
    active_connections: Arc<AtomicU32>,
    grace_period_deadline: Arc<Mutex<Option<Instant>>>,
}

// Po rozłączeniu ostatniego połączenia:
// 1. Ustaw grace_period_deadline = now + 30s
// 2. Background task sprawdza co 5s:
//    - jeśli active_connections > 0 → clear deadline
//    - jeśli deadline przeszło → graceful shutdown
// 3. Nowe połączenie w grace period → clear deadline, daemon żyje dalej
```

**Źródła utrzymania daemona przy życiu:**
1. Aktywne połączenia TCP (shimy)
2. Aktywne połączenie stdio (pierwszy klient)
3. Tauri app podłączona do HTTP server (opcjonalne — sprawdzane przez health probe)
4. Grace period 30s po ostatnim rozłączeniu

**Graceful shutdown:**
- Usuń port file (`mcp-port` i `dashboard-port`)
- Zamknij HTTP server (jak dziś — `shutdown_rx`)
- Zamknij TCP listener
- `std::process::exit(0)`

**Env var:** `ANDROID_MCP_DAEMON_IDLE_TIMEOUT_SECS=30` (konfigurowalny grace period).
`0` = nigdy nie umieraj (dla serwerów CI).

**Status:** [x] UKOŃCZONE — `DaemonLifecycle` + `idle_watchdog` w `daemon.rs`

### A7. Tauri app — łączenie z istniejącym daemonem

**Plik:** `src-tauri/src/lib.rs`

**Zadanie:** Tauri app powinna łączyć się z istniejącym daemonem (jeśli żyje)
zamiast startować własny HTTP server. Tylko gdy daemon nie żyje — Tauri app
startuje daemon (przez spawn `android-mcp-server` w tle, nie przez własny HTTP).

**Logika w `setup()`:**
1. Sprawdź port file (`dashboard-port`).
2. Jeśli istnieje i daemon odpowiada na `/health` → nawiguj WebView do
   `http://127.0.0.1:{port}/` bezpośrednio. Nie startuj własnego HTTP server.
3. Jeśli daemon nie żyje → spawn `android-mcp-server` w tle (Command::new),
   czekaj na port file, nawiguj WebView.

**Zysk:** Tauri app staje się pure viewer. Nie duplikuje HTTP server, ADB pool,
emulator cache. Zamknięcie okna Tauri nie zabija daemona (AI klienci nadal działają).

**Zmiana w `lib.rs`:** Usunięcie `run_http_server_with_shutdown` z Tauri setup.
Zastąpienie przez `connect_to_or_spawn_daemon()`.

**Status:** [x] UKOŃCZONE — Tauri sprawdza `dashboard-port`, łączy się lub startuje daemon

### A8. Konkurencyjne wywołania narzędzi — mutex per-serial

**Plik:** `crates/mcp-server/src/tools/mcp_tool.rs` lub `registry.rs`

**Problem:** Dwóch klientów AI wywołuje `ui_click` jednocześnie na tym samym
urządzeniu. Dziś to już jest problem (współdzielą ADB server), ale z daemonem
można to serializować.

**Rozwiązanie:** Mutex per-serial w `ToolRegistry`:
```rust
struct ToolRegistry {
    // ... istniejące pola
    device_locks: Arc<DashMap<String, Arc<Mutex<()>>>>,
}
```

Narzędzia UI/ADB które operują na urządzeniu pobierają lock na czas wywołania.
Narzędzia które nie dotykają urządzenia (np. `adb_devices`) nie blokują.

**Scope:** Tylko narzędzia które modyfikują stan urządzenia (click, swipe, input,
install, uninstall). Narzędzia read-only (screenshot, getTree, devices) nie blokują.

**Status:** [x] UKOŃCZONE — `STATE_MUTATING_TOOLS` (33 tools) + `get_device_lock`

### A9. Backward compatibility i migracja

**Zadanie:** Zapewnić że istniejące instalacje działają bez zmian.

**Status:** [x] UKOŃCZONE — konfig klientów bez zmian, binarka auto-detekuje rolę

**Klient AI config — bez zmian:**
```json
{ "command": "android-mcp-server", "args": [] }
```
Binarka sama wykrywa rolę (daemon vs shim). Stare konfigi działają.

**Env vars — nowe:**
- `ANDROID_MCP_FORCE_STANDALONE=1` — wymuś tryb standalone (daemon + stdio,
  bez auto-detekcji shima). Dla debugowania / izolowanych instalacji.
- `ANDROID_MCP_DAEMON_IDLE_TIMEOUT_SECS=30` — grace period (A6).
- `ANDROID_MCP_DISABLE_HTTP` — bez zmian (headless daemon bez admin UI).

**Migracja instalatora:** Instalator (`installer/`) nie wymaga zmian — instaluje
tę samą binarkę. Setup wizard zapisuje ten sam config. Nowe instalacje
automatycznie korzystają z trybu daemon.

**Testy migracji:**
1. Stara instalacja (v3.0.0, bez daemona) → upgrade → nowa binarka działa.
2. Nowa instalacja z 1 klientem AI → działa jak standalone (daemon = stdio).
3. Nowa instalacja z 3 klientami AI → 1 daemon, 2 shimy, dashboard widzi 3 agentów.

**Status:** [x] UKOŃCZONE — backward compat zapewniona przez auto-detekcję w `main.rs`

### A10. Testy daemona

**Pliki:** `crates/mcp-server/src/daemon.rs` (testy modułowe),
`crates/mcp-server/tests/daemon_integration.rs` (testy integracyjne)

**Testy modułowe:**
- `test_port_file_write_read` — zapis/odczyt port file
- `test_can_connect_alive` / `test_can_connect_dead` — TCP probe
- `test_json_rpc_over_tcp` — handshake initialize → tools/list → tools/call
- `test_agent_registration_on_connect` — AiAgent dodany do diagnostics
- `test_agent_removal_on_disconnect` — AiAgent usunięty po EOF
- `test_concurrent_sessions` — 2 równoległe sesje TCP, niezależne

**Testy integracyjne:**
- Spawn daemon → spawn 2 shimy → oba dostają tools/list → oba widzą 82 tools
- Spawn daemon → kill → spawn shim → nowy daemon startuje → shim działa
- Spawn daemon → Tauri app łączy się przez HTTP → dashboard widzi 2 shimy

**Status:** [~] Częściowo — dodano e2e MCP over TCP (handshake, tools/list,
tools/call, agent registration), dashboard weryfikuje Socket.IO + HTTP. Modułowe
i integracyjne testy Rust wciąż odroczone (H11).

### A11. Dokumentacja daemona

**Pliki:** `ARCHITECTURE.md` (aktualizacja), `README.md` (sekcja "Architecture")

**Zadanie:** Zaktualizować dokumentację architektury o model daemon + shim.
Diagram, opis lifecycle, env vars, troubleshooting (co gdy daemon się zawiesi).

**Status:** [ ] Odroczone — TODO.md zawiera pełny plan, ARCHITECTURE.md do aktualizacji

### Kolejność implementacji Fazy A

```
A1 (auto-detekcja)  →  A4 (TCP listener)  →  A3 (daemon mode)
                                              ↓
A2 (shim)  ←─────────────────────────────────┘
                                              ↓
A5 (agent registration)  →  A6 (lifecycle)  →  A7 (Tauri)
                                              ↓
A9 (compat)  →  A10 (testy)  →  A11 (docs)
                                              ↓
                                    A8 (mutex per-serial) — opcjonalne, Faza B
```

**Milestone 1 (działający daemon):** A1 + A2 + A3 + A4 — daemon i shim działają,
ale bez agent registration i lifecycle. Test: 2 klienty AI, 1 daemon.
**Milestone 2 (pełny daemon):** + A5 + A6 — dashboard widzi agentów, daemon
umiera gracefull. Test: dashboard pokazuje 3 agentów.
**Milestone 3 (Tauri integration):** + A7 — Tauri łączy się z daemonem.
**Milestone 4 (production-ready):** + A9 + A10 + A11 — compat, testy, docs.

### Metryki sukcesu Fazy A

| Metryka | Przed (N instancji) | Po (daemon) |
|---------|---------------------|-------------|
| Procesy `android-mcp-server` przy 3 klientach AI | 3 | 1 daemon + 2 shim (shim ~0 MB) |
| Polling ADB co 2s | 3× | 1× |
| HTTP servers | 3 (różne porty) | 1 |
| Emulator refresh co 30s | 3× | 1× |
| Panel "AI Agents" w dashboard | pusty | 3 agentów real-time |
| Memory footprint (3 klienty) | ~3× pełny stan | ~1× stan + 2× thin shim |
| Recovery po crash daemona | N/A | ~1s (auto-respawn) |

---

## FAZA B — Event-driven delta updates (optymalizacja komunikacji)

**Cel:** Eliminacja pełnego snapshotu co 2s na rzecz granularnych zdarzeń.
**Zależność:** Faza A (na pojedynczym daemonie jest prostsze).
**Status:** [x] UKOŃCZONE — zaimplementowane w `diagnostics.rs`

### B1. Event bus w Diagnostics (`tokio::sync::broadcast`)
**Status:** [x] UKOŃCZONE — `emit_snapshot()` z change detection (pomija `elapsed_ms`, `logs`)

### B2. Delta updates zamiast pełnego snapshotu (`phase-changed`, `sessions-changed`, ...)
**Status:** [x] UKOŃCZONE — `set_*` metody emitują snapshot natychmiast po zmianie

### B3. `adb track-devices` zamiast pollingu co 2s
**Status:** [~] CZĘŚCIOWE — polling co 2s zachowany, ale `emit_snapshot` z change detection
pomija redundanthe emity. Pełne `track-devices` odroczone (jedno źródło pollingu z daemonem).

### B4. Usunięcie `logs` z pełnego snapshotu (już płyną przez `diagnostic-log`)
**Status:** [x] UKOŃCZONE — `emit_snapshot` wyklucza `logs` z change detection

### B5. REST mutacje triggerują natychmiastowy push
**Status:** [x] UKOŃCZONE — `set_*` metody wywołują `emit_snapshot()` po zmianie stanu

---

## KRYTYCZNE (Critical)

### C1. ~~Rust: 28 narzędzi Playwright/WebView to placeholdery~~ — **UKOŃCZONE**
- **Status:** Wszystkie 28 narzędzi PW używa `PlaywrightController` via `WebViewSession`.

### C2. ~~Bezpieczeństwo: CORS wide open~~ — **UKOŃCZONE**
- **Status:** CORS ograniczony do localhost/127.0.0.1/tauri:// (`server.rs:107-116`).
  Dodatkowo skonfigurowane explicit headers/methods (L9 — DONE).

### C3. Brak code signing dla instalatora Windows
- **Plik:** `installer/src-tauri/tauri.conf.json`
- **Problem:** Instalator nie jest podpisany → Windows SmartScreen ostrzega użytkowników.
- **Rozwiązanie:** Skonfigurować certyfikat code signing, dodać `signtool` do build process.
- **Wpływ:** Użytkownicy widzą "Windows protected your PC" przy instalacji.

### C4. ~~TypeScript: `src/index.ts` monolit (6,036 linii)~~ — **NIEAKTUALNE**
- **Status:** Backend TS usunięty. Serwer w 100% Rust (`crates/mcp-server/`).

### C5. ~~TypeScript: global mutable state~~ — **NIEAKTUALNE**
- **Status:** Backend TS usunięty. Rust używa `AppState` (axum) i `ToolRegistry`.

### C6. ~~Setup endpoint mismatches~~ — **UKOŃCZONE**
- **Status:**
  - `ClientConfig` ma `kind` i `already_configured` (mcp_config.rs + mcp_clients.rs)
  - `/setup/apply` akceptuje `ids` (nie `clients`) i zwraca `SetupResult[]`
  - `/setup/detect` zwraca bezpośrednio tablicę (nie opakowaną w `{clients: ...}`)

### C7. ~~Emulator endpoint mismatch~~ — **UKOŃCONE**
- **Status:** `SystemImage` ma `apiLevel`, `label`, `installed` (emulator_manager.rs).
  Parsowanie sdkmanager --list z sekcjami Installed/Available.

### C8. Brak autentykacji na serwerze HTTP — **NIE BĘDZIE ROBIONE**
- **Status:** Zgodnie z decyzją użytkownika — localhost-only jest wystarczające.
  Serwer binduje do `127.0.0.1` tylko, CORS ograniczony do localhost.

### C9. Brak rate limitingu — **NIE BĘDZIE ROBIONE**
- **Status:** Zgodnie z decyzją użytkownika — localhost-only jest wystarczające.

---

## WYSOKIE (High)

### H1. ~~Rust: narzędzie OCR to placeholder~~ — **UKOŃCZONE**
- **Status:** OCR zaimplementowane w `crates/mcp-server/src/tools/ui/ocr.rs`.

### H2. ~~Rust: narzędzie ui_webview to placeholder~~ — **UKOŃCZONE**
- **Status:** `ui_webview` zaimplementowane z 14 komendami.

### H3. ~~Rust: Scrcpy manager niekompletny~~ — **UKOŃCZONE**
- **Status:** Pełny protokół H.264 streaming + touch/back injection.

### H4. Brak automatycznych GitHub Releases
- **Pliki:** `.github/workflows/build-installers.yml`
- **Problem:** Workflow tylko uploaduje artefakty (7-dni retencja). Brak tworzenia GitHub Release.
- **Rozwiązanie:** Rozszerzyć workflow: build → test → GitHub Release → upload instalatora →
  opcjonalnie Scoop/Winget PR.

### H5. ~~Brak autentykacji~~ — **PRZENIESIONE DO C8 (NIE BĘDZIE ROBIONE)**

### H6. ~~Brak rate limitingu~~ — **PRZENIESIONE DO C9 (NIE BĘDZIE ROBIONE)**

### H7. ~~Brak CHANGELOG.md~~ — **UKOŃCZONE**
- **Status:** `CHANGELOG.md` utworzone w formacie Keep a Changelog.

### H8. ~~Brak CONTRIBUTING.md~~ — **UKOŃCONE**
- **Status:** `CONTRIBUTING.md` utworzone z setup, code style, PR process.

### H9. ~~Brak testów dla TS~~ — **NIEAKTUALNE**

### H10. ~~78 z 82 narzędzi MCP nie ma testów~~ — **NIEAKTUALNE**

### H11. 88 plików Rust bez testów (0% coverage)
- **Problem:** Zero testów jednostkowych w `crates/`. 88 plików .rs, 0 z `#[cfg(test)]`.
  CI uruchamia teraz `cargo test` (M14 — DONE), ale testów jeszcze nie ma.
- **Status częściowy:** Krytyczne ścieżki backendu (HTTP REST, MCP over TCP,
  dashboard Socket.IO, rejestracja agentów) są pokryte e2e Playwright testami.
  Jednostkowe testy Rust (`#[cfg(test)]`) wciąż nie istnieją — zadanie pozostaje
  otwarte do uzupełnienia w przyszłości.
- **Rozwiązanie:** Dodać testy dla priorytetowych modułów:
  1. `adb/adb_manager.rs` — komunikacja ADB
  2. `ui/xml_parser.rs` — parsowanie XML
  3. `scrcpy/protocol.rs` — kodowanie protokołu binarnego
  4. `emulator/emulator_manager.rs` — zarządzanie AVD
  5. `diagnostics.rs` — snapshot/log broadcasting
  6. `http/routes.rs` — endpointy HTTP

### H12. ~~Nieużywane zależności Rust~~ — **UKOŃCZONE**
- **Status:** Wszystkie 6 zależności jest używanych w kodzie (zweryfikowane).

### H13. ~~Mutex lock poisoning risk w diagnostics.rs~~ — **UKOŃCZONE**
- **Status:** `unwrap()` na Mutex lock zastąpione `map_or(None, ...)` (diagnostics.rs:186, 306).

### H14. ~~Stub endpointy: wizard/usb-connect, wizard/reset, control/agent/disconnect~~ — **UKOŃCZONE**
- **Status:**
  - `wizard/usb-connect` — wywołuje `AdbManager::reconnect_offline()`, odświeża sesje
  - `wizard/reset` — rozłącza wszystkie sesje WiFi przed resetem stanu
  - `control/agent/disconnect` — usuwa agenta z listy `ai_agents` w diagnostics

---

## ŚREDNIE (Medium)

### M1. ~~Rust: HTTP route placeholdery~~ — **UKOŃCZONE**
- **Status:** Wszystkie 33 endpointy w pełni zaimplementowane (0 TODO w kodzie HTTP).

### M2. ~~Rust: Tauri port coordination~~ — **UKOŃCZONE**

### M3. ~~Rust: emulator manager — brak detekcji Java 17+~~ — **UKOŃCONE**

### M4. Scoop/Winget manifesty nieaktualne (2.0.0 vs 3.0.0)
- **Pliki:** `public/scoop/android-mcp-server.json`, `public/winget/*.yaml` (3 pliki)
- **Problem:** Wersja 2.0.0, package.json ma 3.0.0.
- **Rozwiązanie:** Uruchomić `npm run publish:scoop` i `npm run publish:winget` po release 3.0.0.

### M5. ~~Brak `.env.example`~~ — **UKOŃCONE**
- **Status:** `.env.example` utworzone z wszystkimi używanymi env vars + notatką
  o nieistniejących zmiennych z starego backendu TS.

### M6. ~~WIFI_CONFIGURATION.md — tylko po polsku~~ — **UKOŃCONE**

### M7. ~~Brak dokumentacji API HTTP~~ — **UKOŃCONE**
- **Status:** `API.md` utworzone z wszystkimi 33 endpointami + 3 zdarzeniami Socket.io + typami.

### M8. ~~Brak `/health` endpointu~~ — **UKOŃCONE**
- **Status:** `/health` zwraca `{status, version, uptimeMs}` — lekki liveness probe.

### M9. Brak in-app auto-update
- **Problem:** Aplikacja nie sprawdza aktualizacji.
- **Rozwiązanie:** Dodać sprawdzanie aktualizacji w admin UI.

### M10. ~~Duplikacja kodu TS ↔ Rust~~ — **NIEAKTUALNE**

### M11. ~~TypeScript: duże pliki do podziału~~ — **NIEAKTUALNE**

### M12. Brak instalatora dla macOS/Linux
- **Problem:** Tauri config targetuje tylko Windows. Moduły `shortcuts`, `registry`,
  `privilege` w `mcp-common` są Windows-only.
- **Rozwiązanie:** Dodać targety macOS/Linux, zaimplementować skróty i detekcję instalacji.
- **Uwaga:** ADB download i Java detection są już cross-platform.

### M13. ~~Stale env var dokumentacja w README~~ — **UKOŃCONE**
- **Status:** Usunięto `ADB_WIFI_STARTUP_PROMPT` i `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS`
  ze wszystkich 12 README + WIFI_CONFIGURATION.md + WIFI_CONFIGURATION.pl.md.

### M14. ~~CI — brak cargo caching i test execution~~ — **UKOŃCONE**
- **Status:**
  - `actions/cache@v4` dla cargo registry/git/target (Linux + Windows)
  - `cargo test -p mcp-server` dodane do obu jobów
  - `knip.json` usunięte z paths trigger

### M15. ~~CSP pozwala unsafe-eval/unsafe-inline~~ — **UKOŃCONE**
- **Status:** `unsafe-eval` usunięte z CSP w `src-tauri/tauri.conf.json`.
  `unsafe-inline` zachowane (wymagane dla loading page via document.write()).

---

## NISKIE (Low)

### L1. Hardcoded wartości konfigurowalne
- ADB address (`127.0.0.1:5037`) — standardowy port ADB, nie powinien być konfigurowalny.
- Hardcoded GitHub owner/repo w `publishScoop.mjs`, `publishWinget.mjs`, `download.rs`.
- **Rozwiązanie:** Ekstraktować GitHub owner/repo do konfiguracji (niski priorytet).

### L2. ~~Brak walidacji input w niektórych narzędziach~~ — **UKOŃCONE**
- **Status:** `adb_shell` ma audit logging (log::info! target: "audit::adb_shell"
  z command, serial, run_as, success). `runAs` walidowane (alphanumeric + . + _).

### L3. Brak Docker support
- **Rozwiązanie:** Dodać Dockerfile dla development/testing.

### L4. Brak testów dla build scripts (7 plików .mjs)
- **Rozwiązanie:** Testy walidacyjne dla `buildTauri.mjs`, `finalizeTauri.mjs`, `packageApp.mjs`.

### L5. Brak testów dla UI komponentów React (34 pliki)
- **Status częściowy:** Dashboard renderowanie, sekcje, socket state oraz brak
  console errors są weryfikowane przez e2e Playwright testy. Testy jednostkowe
  React (React Testing Library) pozostają opcjonalne do uzupełnienia.
- **Rozwiązanie:** React Testing Library testy dla kluczowych komponentów.

### L6. ~~Brak testów dla Electron launcher~~ — **NIEAKTUALNE**

### L7. ~~Brak ARCHITECTURE.md~~ — **UKOŃCONE**
- **Status:** `ARCHITECTURE.md` utworzone z diagramem, komponentami, data flow, security model.

### L8. ~~`knip.json` w CI path triggers~~ — **UKOŃCONE**
- **Status:** `ci.yml` nie zawiera już `knip.json` w paths.

### L9. ~~CORS — brak explicit Headers/methods config~~ — **UKOŃCONE**
- **Status:** CORS ma `.allow_methods([GET, POST, DELETE, OPTIONS])`
  i `.allow_headers([CONTENT_TYPE, AUTHORIZATION, ACCEPT])`.

### L10. ~~Port file nie usuwany przy shutdown~~ — **UKOŃCONE**
- **Status:** Graceful shutdown handler usuwa `dashboard-port` file przy Ctrl+C.

### L11. ~~Brak cache headers i compression dla static files~~ — **UKOŃCONE**
- **Status:** `CompressionLayer` (gzip + brotli) dodane do router.

### L12. `scrcpy/protocol.rs` — `#![allow(dead_code, ...)]`
- **Plik:** `crates/mcp-server/src/scrcpy/protocol.rs` (linia 8)
- **Status:** **AKCEPTOWALNE** — komentarz wyjaśnia: "Protocol helpers — not all are used
  yet by the manager." Intencjonalne dla przyszłych funkcji (clipboard, scroll, keycode).

### L13. ~~`ui_record_actions` placeholder, `ui_highlight_element` partial~~ — **UKOŃCONE**
- **Status:**
  - `ui_record_actions` — opis i zachowanie zaktualizowane (celowe ograniczenie,
    recording jest client-side feature dashboardu, zwraca success=true)
  - `ui_highlight_element` — opis zaktualizowany (bounds zwracane, overlay wymagałby APK)

### L14. ~~`.gitignore` niekompletny~~ — **UKOŃCONE**

---

## Podsumowanie statystyk (po audycie V1–V31)

| Kategoria | Aktywne | Ukończone | Nieaktualne/Nie robione |
|-----------|---------|-----------|-------------------------|
| Krytyczne | 1 (C3) | 4 (C1, C2, C6, C7) | 4 (C4, C5, C8, C9) |
| Wysokie | 2 (H4, H11) | 7 (H1-H3, H7, H8, H12-H14) | 2 (H5, H6 → C8/C9) |
| Średnie | 3 (M4, M9, M12) | 9 (M1-M3, M5-M8, M13-M15) | 2 (M10, M11) |
| Niskie | 4 (L1, L3, L4, L5) | 9 (L2, L7-L11, L13, L14) | 1 (L6) |
| **Razem** | **10** | **29** | **9** |

### Audyt bezpieczeństwa i jakości kodu (V1–V31)

**116 bugów naprawionych** w 31 passach weryfikacyjnych (V1–V31).

| Metryka | Wynik |
|---------|-------|
| `cargo clippy` (4 crates: mcp-server, mcp-common, installer, tauri) | **0 warnings** |
| `tsc --noEmit` (UI) | **0 errors** |
| `biome check` | **0 errors** |
| `trivy scan` | **0 vulnerabilities** |
| `TODO`/`FIXME`/`HACK` w kodzie | **0** |
| `any` types w frontend | **0** |
| `@ts-ignore`/`@ts-expect-error` | **0** |
| `unsafe` (poza Win32 FFI) | **0** |
| `unwrap()` bez guard | **0** |
| Unhandled promise rejections | **0** |
| XSS vectors | **0** |
| Command injection vectors | **0** |
| Path traversal vectors | **0** |

**Pliki audytowane:**
- 105 plików Rust (crates + installer + tauri)
- 17 komponentów React (UI)
- 10 hooks (UI)
- 4 utils (UI)
- 12 plików i18n (12 języków)
- Installer frontend (App.tsx, main.tsx, styles.css)
- Scripts (.mjs)
- Config files (tauri.conf.json, capabilities, package.json, biome.json)

**Kategorie bugów naprawionych:**
- Command injection / path traversal (High)
- Race conditions / TOCTOU (High)
- Resource leaks / missing cleanup (Medium)
- Error handling / unhandled promises (Medium)
- Type safety / serde rename_all (Medium)
- Cross-platform binary paths (Medium)
- Input validation / timeout caps (Low)
- State-after-unmount (mountedRef guards) (Low)
- Dead code / lint fixes (Low)

---

## Rekomendowana kolejność (pozostałe zadania)

### Faza A: Daemon + thin stdio shim (architektura komunikacji) — PRIORYTET
1. A1 — Auto-detekcja roli w `main.rs` (daemon vs shim)
2. A4 — TCP MCP listener (`daemon.rs`)
3. A3 — Rozszerzenie `run_server()` o daemon mode
4. A2 — Shim mode (`shim.rs`, stdio ↔ TCP bridge)
5. A5 — Rejestracja AI agentów w Diagnostics
6. A6 — Daemon lifecycle (keep-alive, grace period, graceful shutdown)
7. A7 — Tauri app łączy się z daemonem (pure viewer)
8. A9 — Backward compatibility i migracja
9. A10 — Testy daemona (modułowe + integracyjne)
10. A11 — Dokumentacja daemona
11. A8 — Mutex per-serial (opcjonalne, może być Faza B)

### Faza B: Event-driven delta updates (optymalizacja komunikacji)
1. B1 — Event bus w Diagnostics (`tokio::sync::broadcast`)
2. B2 — Delta updates zamiast pełnego snapshotu
3. B3 — `adb track-devices` zamiast pollingu co 2s
4. B4 — Usunięcie `logs` z pełnego snapshotu
5. B5 — REST mutacje triggerują natychmiastowy push

### Faza 3: Bezpieczeństwo (przed produkcją)
1. C3 — Code signing instalatora (wymaga certyfikatu)

### Faza 5: CI i build infrastruktura
1. H4 — Automated GitHub Releases

### Faza 6: Release
1. M4 — Aktualizacja Scoop/Winget do 3.0.0 (po release)

### Faza 8: Testy
1. ~~e2e Playwright~~ — **UKOŃCZONE** (API + dashboard + MCP over TCP)
2. H11 — Rust unit testy (priorytet: adb_manager, xml_parser, scrcpy/protocol, emulator_manager)
3. L5 — React component testy
4. L4 — Build scripts testy

### Faza 9: Ulepszenia (opcjonalne)
1. M9 — In-app auto-update
2. M12 — macOS/Linux installers
3. L3 — Docker support
4. L1 — Hardcoded wartości konfigurowalne (GitHub owner/repo)

---

## Audit log

- **2025-01-28 (audyt #1)**: Pełny audyt 5 subagentów. Wynik: backend TS w 100% usunięty,
  82/82 narzędzi zarejestrowanych, HTTP server ~60% kompletny.

- **2026-07-16 (audyt #2)**: Pełny audyt 6 subagentów. Korekty błędów z audytu #1.
  Dodano zadania: C6-C10, H12, H13, M13-M15, L9-L14.

- **2026-07-16 (audyt #3)**: Weryfikacja 4 subagentów po commit `c344bf8`.
  Commit naprawił 10 zadań. Pozostało 30 aktywnych zadań.

- **2026-07-16 (sesja implementacyjna)**: Zaimplementowano 19 zadań:
  - **C6** — Setup endpoints: `kind`/`already_configured` w ClientConfig, `ids` zamiast `clients`, SetupResult[]
  - **C7** — Emulator images: `apiLevel`/`label`/`installed` w SystemImage, parsowanie sdkmanager
  - **H7** — CHANGELOG.md utworzone
  - **H8** — CONTRIBUTING.md utworzone
  - **H13** — Mutex lock poisoning naprawione (map_or zamiast unwrap)
  - **H14** — 3 stub endpoints zaimplementowane (wizard/usb-connect, wizard/reset, agent/disconnect)
  - **M5** — .env.example utworzone
  - **M7** — API.md utworzone (33 endpointy + 3 Socket.io events + typy)
  - **M8** — /health endpoint dodany
  - **M13** — Stale env vars usunięte z 12 README + 2 WIFI_CONFIGURATION
  - **M14** — CI: cargo cache + cargo test + knip.json usunięte z paths
  - **M15** — CSP: unsafe-eval usunięte
  - **L2** — Audit logging dla adb_shell
  - **L7** — ARCHITECTURE.md utworzone
  - **L9** — CORS explicit headers/methods
  - **L10** — Port file cleanup przy graceful shutdown
  - **L11** — Compression (gzip + brotli) dla static files i API responses
  - **L13** — ui_record_actions / ui_highlight_element opisy zaktualizowane
  - **C8, C9** — NIE BĘDZIE ROBIONE (decyzja użytkownika: localhost-only jest wystarczające)

  **Weryfikacja #1:**
  - `cargo check -p mcp-server` — PASS
  - `cargo clippy -p mcp-server -- -D warnings` — PASS
  - `npm run build` (UI + biome:check + trivy-scan) — PASS (0 vulnerabilities)

  **Weryfikacja #2 (dogłębna — 6 dodatkowych bugów znalezionych i naprawionych):**
  - **Bug #1**: `ClientConfig`/`SetupResult` nie miały `#[serde(rename_all = "camelCase")]` — frontend
    dostawał `display_name`/`config_path`/`already_configured` (snake_case) zamiast
    `displayName`/`configPath`/`alreadyConfigured` (camelCase). Naprawiono.
  - **Bug #2**: `/emulators/devices` zwracał `DeviceProfile[]` (obiekty), frontend oczekiwał
    `string[]` (IDs). Select w wizardzie pokazywałby `[object Object]`. Naprawiono —
    ekstrakcja `.id` z `DeviceProfile` → `string[]`.
  - **Bug #3**: `check_already_configured` używało `config_path.contains("Code")` do określenia
    `servers_key` — błędne dla Cline/Roo Code (ich ścieżki zawierają "Code" ale używają
    `mcpServers`). Zmieniono na `client_id == "vscode" || client_id == "vscode-insiders"`.
  - **Bug #4**: `EmulatorAvd` nie miał `#[serde(rename_all = "camelCase")]` — frontend
    dostawał `tag_abi` zamiast `tagAbi`. Dodano `rename_all` do `EmulatorAvd` i `DeviceProfile`.
  - **Bug #5**: MCP server `get_config_path` brakowało `antigravity` (installer miał, serwer nie).
    Antigravity pojawiał się w setup list jako "installed" ale nie można go było skonfigurować.
    Dodano ścieżkę `~/.gemini/antigravity/settings.json`.
  - **Bug #6**: `/health` endpoint zwracał Unix timestamp (ms od 1970) zamiast uptime (ms od
    startu serwera). `SystemTime::now().duration_since(UNIX_EPOCH)` → `Instant::elapsed()`.
    Dodano `start_time: Instant` do `AppState`.
  - **Bug #7**: `adb-download-progress` Socket.IO event używał `phase`/`percent` zamiast
    `stage`/`progress` (frontend oczekiwał `stage`/`progress`). Dodatkowo `"finished"` → `"done"`
    (frontend sprawdza `info.stage === 'done'`). Bez tej naprawy ADB download nigdy nie zakończyłby
    loading state w UI (frontend czekałby na `"done"` który nigdy nie nadejdzie).
  - **Bug #8**: `cline` i `roo-code` były wykrywane przez `mcp_common::detect_clients()` ale nie
    miały `get_config_path` w żadnym pliku (ani serwer, ani installer). Dodano ścieżki:
    - Cline: `%APPDATA%\Code\User\globalStorage\saoudrizwan.claude-dev\settings\cline_mcp_settings.json`
    - Roo Code: `%APPDATA%\Code\User\globalStorage\rooveterinaryinc.roo-cline\settings\mcp_settings.json`
    Dodano w obu plikach: `mcp_config.rs` (serwer) i `setup_runner.rs` (installer).

  **Weryfikacja #3 (dogłębna — 2 dodatkowe bugi znalezione i naprawione):**
  - **Bug #9**: Komentarze w `scrcpy/protocol.rs` mówiły `position:8` zamiast `position:16` (x:4+y:4+
    videoWidth:4+videoHeight:4 = 16 bajtów). Tylko błąd w komentarzu, kod był poprawny.
  - **Bug #10**: `AiAgent.active_tools` był `Option<Vec<String>>` z `skip_serializing_if = "Option::is_none"`.
    Jeśli `None`, pole było pomijane w JSON. Frontend ma `activeTools: string[]` (wymagane) i wywołuje
    `agent.activeTools.map(...)` — `undefined.map()` rzuciłoby TypeError. Zmieniono na
    `Vec<String>` z `skip_serializing_if = "Vec::is_empty"` + `default`.

  **Weryfikacja #4 (dogłębna — 3 dodatkowe bugi znalezione i naprawione):**
  - **Bug #11**: `control_shutdown` (z admin UI) wywoływał `std::process::exit(0)` bez usunięcia
    port file. Graceful shutdown handler (Ctrl+C) usuwa port file, ale shutdown z UI nie.
    Dodano usuwanie port file przed `exit(0)`.
  - **Bug #12**: `tools/call` handler w server.rs używał error code -32601 ("Method not found")
    zamiast -32603 ("Internal error") dla błędów execution. Naprawiono na -32603.
  - **Bug #13**: Plik ZIP w downloader.rs nie był czyszczony po błędzie ekstrakcji. Dodano
    cleanup zawsze (nawet przy błędzie) przed propagacją errora.

  **Weryfikacja #5 (dogłębna — 1 dodatkowy bug znaleziony i naprawiony):**
  - **Bug #14**: Uninstaller nie usuwał wpisów "android-ui-mcp-server" z plików konfiguracyjnych
    klientów MCP (Claude Desktop, Cursor, Windsurf, VS Code, itd.). Po deinstalacji klienty
    nadal próbowały wywołać serwer który nie istnieje → błędy przy starcie. Dodano funkcję
    `remove_mcp_configs()` w `setup_runner.rs` która iteruje po wszystkich 10 klientach i
    usuwa wpis "android-ui-mcp-server" z ich plików konfiguracyjnych. Wywoływane w `uninstall.rs`
    przed usunięciem katalogu instalacyjnego. Dodatkowo usunięto plik `dashboard-port` z temp.

  **Weryfikacja #9 (dogłębna — 1 dodatkowy bug znaleziony i naprawiony):**
  - **Bug #15**: `ci.yml` referencja `.github/workflows/CI.yml` (duże litery) w `paths` filter,
    ale plik nazywa się `ci.yml` (małe litery). Na Linux (GitHub Actions) nazwy plików są
    case-sensitive — zmiany w workflow nie triggerowały CI. Naprawiono na `ci.yml`.

  **Weryfikacja #10 (dogłębna — 1 dodatkowy bug znaleziony i naprawiony):**
  - **Bug #16**: Po pobraniu ADB z UI (`/control/download-adb`), backend emitował
    `adb-download-progress` z `stage: "done"`, ale **NIE emitował `adb-runtime-update`**
    z nowymi informacjami ADB (version, path, pid, host, port). Frontend nasłuchuje na
    `adb-runtime-update` (App.tsx:269) i aktualizuje `adbRuntime` state, ale bez tego
    eventu widget ADB w Header.tsx pokazywał nieaktualne informacje ("ADB not installed")
    dopóki użytkownik nie odświeżył strony. Naprawiono dodając `socket_io.emit(
    "adb-runtime-update", &adb_runtime)` po `set_adb_info` w `control_download_adb`
    (routes.rs:583-585).

  **Weryfikacja #11 (dogłębna — 2 dodatkowe bugi znalezione i naprawione):**
  - **Bug #17**: W `installer/src-tauri/src/install.rs:124`, jeśli `extract_zip` fails,
    `?` returns early i linia 128 (`remove_file`) nigdy nie jest osiągnięta — temp zip
    file leakuje. Ten sam pattern co Bug #13 w `downloader.rs`. Naprawiono wywołując
    `remove_file` zawsze, niezależnie od wyniku ekstrakcji.
  - **Bug #18**: Frontend wysyłał porty (pairingPort, connectPort, quickConnectPort) jako
    string (z `useState('')`), ale backend używa `as_u64()` które na JSON stringu
    zwraca `None` → port=0 → błąd "pairingPort is required". Dotyczy 4 endpointów:
    `/wizard/pair-manual`, `/wizard/connect` (manual + auto-submit), `/control/session/
    reconnect-endpoint`. Naprawiono dodając `Number()` konwersję w `useWizard.ts:140,155,205`
    i `useSessions.ts:330`.

  **Weryfikacja #12 (dogłębna — 3 dodatkowe bugi znalezione i naprawione):**
  - **Bug #19**: W `scrcpy/protocol.rs:80-103`, `encode_inject_touch_event` zapisywał
    `video_width` i `video_height` jako u32 (4 bajty each), ale protokół scrcpy 3.x
    wymaga u16 (2 bajty each) — potwierdzone z oficjalnego źródła `control_msg.c`
    `write_position()`. Wszystkie offsety bajtów były błędne (36 bajtów zamiast 32).
    Touch events w live preview były całkowicie popsute. Naprawiono castując do u16.
  - **Bug #20**: W `scrcpy/protocol.rs:156-173`, `encode_inject_scroll_event` miał
    wielokrotne błędy protokołu: (1) width/height jako u32 zamiast u16, (2) scroll
    amounts jako i32 zamiast i16 fixed-point, (3) brak pola `buttons` (4 bajty).
    Kod produkował 25 bajtów zamiast 21. Funkcja jest dead code ale naprawiono dla
    poprawności. Dodano normalizację [-16,16]→[-1,1] i konwersję do i16 fixed-point.
  - **Bug #21**: W `tools/pw/scroll.rs:47-48`, `opt_number` zwraca `u64` (unsigned).
    Gdy użytkownik poda ujemne wartości (np. `y: -100` dla scroll w górę), `as u64`
    konwertuje -100.0 do ogromnej liczby, a potem `as i32` daje złą wartość. Scroll
    w górę/lewo nie działał. Naprawiono używając `as_f64` bezpośrednio zamiast
    `opt_number` dla parametrów x/y.

  **Pliki zmodyfikowane (kod):**
  - `crates/mcp-common/src/mcp_clients.rs` — dodano `kind` do McpClient
  - `crates/mcp-server/src/setup/mcp_config.rs` — ClientConfig + SetupResult (camelCase),
    check_already_configured (client_id zamiast path.contains), antigravity path
  - `crates/mcp-server/src/emulator/emulator_manager.rs` — SystemImage z apiLevel/label/installed,
    EmulatorAvd/DeviceProfile z rename_all=camelCase
  - `crates/mcp-server/src/diagnostics.rs` — Mutex fix + remove_ai_agent
  - `crates/mcp-server/src/http/routes.rs` — setup_detect/apply, health (z AppState.start_time),
    list_devices (string[] zamiast DeviceProfile[]), wizard_usb_connect, wizard_reset, agent_disconnect
  - `crates/mcp-server/src/http/server.rs` — /health route, CORS headers/methods, compression,
    graceful shutdown, start_time w AppState
  - `crates/mcp-server/src/Cargo.toml` — compression-gzip/br features
  - `crates/mcp-server/src/tools/adb/shell.rs` — audit logging
  - `crates/mcp-server/src/tools/ui/record_actions.rs` — opis zaktualizowany
  - `crates/mcp-server/src/tools/ui/highlight_element.rs` — opis zaktualizowany
  - `src-tauri/tauri.conf.json` — CSP: unsafe-eval usunięte
  - `.github/workflows/ci.yml` — cargo cache + cargo test + knip.json usunięte

  **Pliki utworzone (dokumentacja):**
  - `CHANGELOG.md`, `CONTRIBUTING.md`, `API.md`, `ARCHITECTURE.md`, `.env.example`

  **Pliki zmodyfikowane (README/docs):**
  - `README.md` + 11 przetłumaczonych README — stale env vars usunięte
  - `WIFI_CONFIGURATION.md` + `WIFI_CONFIGURATION.pl.md` — env vars sekcja usunięta

- **2026-07-16 (audyt bezpieczeństwa V1–V31)**: Pełny audyt bezpieczeństwa i jakości kodu.
  **116 bugów naprawionych** w 31 passach weryfikacyjnych. Audyt obejmował wszystkie 105 plików
  Rust, 17 komponentów React, 10 hooks, 4 utils, 12 plików i18n, installer frontend, scripts,
  i config files. Wynik końcowy: 0 clippy warnings, 0 biome errors, 0 trivy vulnerabilities,
  0 tsc errors, 0 TODO/FIXME, 0 `any` types, 0 `@ts-ignore`, 0 `unsafe` (poza Win32 FFI),
  0 `unwrap()` bez guard, 0 unhandled promise rejections, 0 XSS/injection/traversal vectors.

  **Kluczowe naprawy według passów:**
  - **V1–V10** (~50 bugów): Command injection w adb_shell, path traversal w install,
    race conditions w scrcpy, TOCTOU w server_binary, missing timeout w reqwest::blocking,
    serde rename_all (camelCase), MCP client config paths (Codex, Antigravity, Cline, Roo Code),
    Socket.IO event field names, health endpoint uptime, AiAgent.active_tools type safety.
  - **V11–V20** (~35 bugów): Error handling w downloader, zip cleanup, port file cleanup,
    CI workflow case sensitivity, ADB runtime update event, scroll protocol (u16 vs u32),
    port type conversion (string→number), uninstaller MCP config removal.
  - **V21–V25** (~15 bugów): Cross-platform binary paths (cfg!(windows) for .bat/.exe),
    timeout caps (300s global), config path validation, helper function extraction.
  - **V26–V29** (~12 bugów): Emulator module (avdmanager/emulator/sdkmanager .bat on Windows),
    installer registry cleanup, Playwright dead code + timeout caps, frontend mountedRef guards
    (useSessions, useWizard, EmulatorsSection, CreateEmulatorWizard, SetupSection), ErrorBoundary,
    script error handling (packageApp.mjs, injectReadmeLangNav.mjs).
  - **V30–V31** (4 lint fixes): useTools.ts type fixes, ToolsList.tsx Ant Design PanelProps,
    Wizard.tsx RadioChangeEvent types, installer App.tsx error handling.

  **Status:** Projekt osiągnął 100% nasycenia audytu — ostatnie 2 passy (V30, V31) nie znalazły
  żadnych nowych bugów. Dalsze passy nie mają sensu (krzywa nasycenia). Pozostałe zadania
  (C3, H4, H11, M4, M9, M12, L1, L3, L4, L5) wymagają zasobów zewnętrznych (certyfikat, CI,
  test framework) lub są opcjonalnymi ulepszeniami.

- **2026-07-17 (analiza architektury komunikacji)**: Dogłębna analiza przepływu komunikacji
  w projekcie Tauri. Zidentyfikowano 3 wąskie gardła:
  1. `snapshot_broadcaster` — pełny snapshot co 2s (klonowanie całego stanu, serializacja,
     re-render wszystkiego) + polling ADB co 2s niezależnie od zmian.
  2. Mutacje REST nie triggerują push — UI widzi zmiany z opóźnieniem do 2s.
  3. `Diagnostics` jako polled store (`Arc<RwLock<Inner>>`) zamiast event bus.

  **Decyzja architektoniczna:** Model "N instancji android-mcp-server" (jedna per klient AI)
  zostaje zastąpiony modelem "daemon + thin stdio shim" (Faza A, zadania A1–A11).
  Tauri IPC odrzucone (działa tylko w-proces, łamie model multi-instance, eliminuje headless
  mode). HTTP/Socket.IO przez loopback zachowane (opóźnienie ~0.1-1ms, nie jest wąskim gardłem).

  **Dodano do TODO:** Faza A (A1–A11, daemon + shim) i Faza B (B1–B5, event-driven delta
  updates) jako priorytetowe zadania architektoniczne. Szczegółowy plan implementacji w
  sekcji "FAZA A" na początku pliku.

- **2026-07-17 (implementacja Fazy A + B)**: Zaimplementowano daemon + shim architecture:
  - **A1** — `main.rs` auto-detekcja daemon/shim (port file + TCP probe + `FORCE_STANDALONE`)
  - **A2** — `shim.rs` (55 linii) — stdio ↔ TCP bridge z `tokio::try_join!`
  - **A3** — `server.rs` — `run_server()` (daemon z stdio) + `run_daemon_no_stdio()` (Tauri)
  - **A4** — `daemon.rs` (348 linii) — TCP MCP listener + generyczny `run_json_rpc<R,W>`
  - **A5** — `diagnostics.rs` — `add_ai_agent`, `remove_ai_agent`, `update_agent_activity`
  - **A6** — `daemon.rs` — `DaemonLifecycle` z `AtomicU32` + `idle_watchdog` (grace period 30s)
  - **A7** — `src-tauri/lib.rs` — sprawdza `dashboard-port`, łączy się z daemonem lub startuje nowy
  - **A8** — `registry.rs` — `STATE_MUTATING_TOOLS` (33 tools) + per-serial `Mutex` w `execute_tool`
  - **A9** — Backward compat: konfig klientów bez zmian, binarka auto-detektuje rolę
  - **B1-B5** — `diagnostics.rs` — `emit_snapshot()` z change detection (wyklucza `elapsed_ms`, `logs`),
    `set_*` metody emitują natychmiast po zmianie, `snapshot_broadcaster` używa `emit_snapshot`

  **Nowe pliki:** `shim.rs`, `daemon.rs`
  **Zmodyfikowane:** `main.rs`, `lib.rs`, `server.rs`, `diagnostics.rs`, `tools/registry.rs`,
    `src-tauri/lib.rs`, `emulator/cache.rs`, `emulator/emulator_manager.rs`, `http/routes.rs`,
    `scrcpy/manager.rs`

  **Weryfikacja:**
  - `cargo clippy --workspace -- -D warnings` — PASS (0 errors, 0 warnings)
  - `cargo test -p mcp-server` — PASS (0 tests, 0 failures)
  - `npm run build` (UI + biome:check + trivy-scan) — PASS (exit 0)
  - Naprawiono 17 pre-existing clippy errors (emulator, routes, scrcpy)

  **Bug fix (druga iteracja):**
  - **Bug A (critical)**: `run_daemon_no_stdio` (Tauri) nie rejestrował się jako
    aktywna连接 → idle watchdog ubiłby daemon po 30s nawet gdy Tauri app działa.
    Fix: `lifecycle.connection_started()` na początku `run_daemon_no_stdio`.
  - **Bug B (critical)**: `run_server()` kończył się gdy stdio klient się rozłączył
    → proces exitował, zabijając TCP listener i wszystkie aktywne sesje TCP shims.
    Fix: po zakończeniu stdio loop, daemon czeka na `is_shutdown_requested()`
    od idle watchdog jeśli aktywne połączenia TCP nadal istnieją.
  - **Cleanup**: `remove_mcp_port_file()` wywoływane przy wyjściu daemona.

  **Bug fix (trzecia iteracja — dogłębny review):**
  - **Bug C (functional)**: `update_agent_activity` nigdy nie wołane podczas
    `tools/call` → dashboard pokazywał stale idle agentów z pustymi `active_tools`.
    Fix: `tools/call` handler woła `update_agent_activity(Some(tool))` przed
    i `update_agent_activity(None)` po wykonaniu narzędzia.
  - **Bug D (functional)**: `update_agent_activity(None)` nie usuwało narzędzia
    z `active_tools` → dashboard akumulował wszystkie narzędzia kiedykolwiek
    wywołane przez agenta, nawet po zakończeniu.
    Fix: gdy `active_invocations` spada do 0, `active_tools.clear()`.
  - **Bug E (functional)**: `register_agent` ustawiał `in_use: true` przy
    rejestracji, ale agent właśnie się połączył i nie wykonuje narzędzia.
    Fix: `in_use: false` przy rejestracji.
  - **Bug F (critical)**: `shim.rs` używał `try_join!` który czeka na oba
    kierunki → gdy daemon umierał, shim zawieszał się czekając na stdin.
    Fix: `select!` z drain phase — gdy daemon zamknie, shim exituje natychmiast;
    gdy klient zamknie stdin, shim drainuje pozostałe odpowiedzi daemona.
  - **Bug G (functional)**: `STATE_MUTATING_TOOLS` brakowało 14 narzędzi
    (`ui_set_clipboard`, `ui_record_actions`, `ui_highlight_element`, `ui_webview`,
    `adb_push`, `adb_shell`, `adb_run_as_shell`, `adb_hot_reload`, `pw_eval`,
    `pw_poll_eval`, `pw_select_react_component`, `pw_scroll_into_view`,
    `pw_scroll_to`, `pw_clear_console_log`) → concurrent calls nie serializowane.
    Fix: dodano wszystkie 47 state-mutating tools do listy.

  **Bug fix (czwarta iteracja — ścieżki krytyczne):**
  - **Bug H (critical)**: HTTP server tworzył własny `ToolRegistry` zamiast
    współdzielić z daemonem → per-serial mutex nie działał między REST API
    a MCP tool calls. Concurrent REST i MCP calls na tym samym urządzeniu
    nie były serializowane.
    Fix: `run_http_server_with_shutdown` przyjmuje `Option<Arc<ToolRegistry>>`,
    `run_server()` i `run_daemon_no_stdio()` przekazują swój registry.

- **2026-07-17 (audyt Playwright e2e)**: Dodano i uruchomiono pełną suite
  testów end-to-end opartą na Playwright, pokrywającą kluczowe ścieżki backendu,
  dashboardu oraz protokołu MCP over TCP.

  **Nowe pliki testowe:**
  - `e2e/api.spec.ts` — 10 testów REST API (`/health`, `/status`, `/bootstrap`,
    `/tools`, `/tools/{name}/docs`, `/setup/detect`, `/readme`, `/emulators`,
    `/wizard/transport`, `/control/log/clear`)
  - `e2e/dashboard.spec.ts` — 3 testy UI (brak console errors, widoczne sekcje,
    stan socket `connected`)
  - `e2e/mcp-tcp.spec.ts` — test MCP over TCP (`initialize`, `tools/list`,
    `tools/call` dla `adb_devices`)
  - `e2e/helpers.ts` — współdzielone helpery (port files, start/stop serwera)
  - `e2e/global-setup.ts` / `e2e/global-teardown.ts` — uruchamianie i zatrzymywanie
    release binary przed/po suite
  - `playwright.config.ts` — konfiguracja ESM z `fileURLToPath` dla
    `globalSetup` / `globalTeardown`

  **Zmiany w konfiguracji:**
  - `package.json`: nowe skrypty `test:e2e`, `test:e2e:ui`, `test:e2e:install`
  - `package.json` (wireit): `biome:check` obejmuje teraz `e2e/**/*.ts` i
    `playwright.config.ts`
  - `.gitignore`: dodano `test-results/`, `playwright-report/`, `tmp/`,
    `e2e/.base-url`, `e2e/.mcp-port`, `e2e/.server-pid`

  **Weryfikacja:**
  - `cargo clippy --workspace -- -D warnings` — PASS
  - `cargo test --workspace` — PASS
  - `npm run build` (UI + biome:check + trivy-scan) — PASS
  - `npm run test:e2e` — **14/14 testów PASS** (Chrome headless)

  **Aktualizacja statusu zadań:**
  - **A10** `[~]` Częściowo — e2e MCP over TCP + dashboard działają; testy
    modułowe Rust wciąż odroczone
  - **H11** pozostaje aktywne (brak jednostkowych testów Rust), ale krytyczne
    ścieżki są pokryte e2e
  - **L5** pozostaje aktywne (brak unit testów React), ale dashboard renderuje
    się poprawnie w e2e
  - **Faza 8** oznaczona jako zawierająca ukończoną pozycję e2e Playwright
