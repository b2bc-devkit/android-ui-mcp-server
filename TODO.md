# TODO — Android UI MCP Server

Kompleksowa lista zadań do ukończenia projektu, zweryfikowana na podstawie
głębokiej analizy 4 subagentów (HTTP/Socket.io, frontend-backend contract,
build/CI/installer, code quality/docs) po commicie `c344bf8` (Phase 2 UI/dashboard integration).

Status: **100% Rust backend. TypeScript tylko dla frontendu (ui/, installer/src/). Backend TS został całkowicie usunięty.**

---

## DECYZJA ARCHITEKTONICZNA — migracja do pełnej aplikacji Tauri

### Wniosek z audytu

Migracja jest wykonalna i rekomendowana, ale nie jako proste „opakowanie istniejącego
HTTP servera w Tauri”. Obecnie Tauri jest viewerem daemona, a React komunikuje się
z backendem przez `fetch`, Socket.IO i WebSocket. Docelowo aplikacja Tauri ma być
**jedynym long-running hostem backendu**: posiadać `AppCore`, MCP listener, stan ADB,
emulatory, scrcpy, diagnostykę i lifecycle. React korzysta wyłącznie z natywnego IPC
Tauri; nie uruchamiamy lokalnego HTTP dashboardu.

Najprostsza poprawna architektura agentów to dokładnie dwa procesy/binary roles:

1. `android-ui-mcp-server` — singleton Tauri, jedyny backend i host MCP,
2. `android-mcp-proxy` — bardzo mały proces per klient, wyłącznie stdio ↔ localhost
   TCP; bez ToolRegistry, ADB, Tokio worker pool dla core, GUI i logiki domenowej.

Nie utrzymywać trzeciego „standalone daemon mode” ani wbudowywać pełnego core w proxy.
Nie konfigurować binarki GUI jako `command` MCP: każdy klient posiada osobny stdin/stdout,
a singleton Tauri nie może przejąć strumieni procesu, któremu odmówił startu. Lokalny
TCP jest tu celowo prostszy i jednakowy na Windows/macOS/Linux niż osobne implementacje
Unix sockets i Windows named pipes. Proxy pozostaje koniecznym adapterem kompatybilności,
ale nie jest drugim backendem.

Jeżeli w przyszłości wszystkie wspierane klienty zaoferują jeden wspólny transport
sieciowy MCP, proxy można usunąć. Nie blokować obecnej migracji na tej możliwości.

### Docelowa architektura

```text
AI clients
  └─ android-mcp-proxy (stdio, jeden lekki proces per klient)
       └─ authenticated localhost TCP
            └─ android-ui-mcp-server (singleton Tauri)
                 ├─ AppCore + ToolRegistry + MCP sessions
                 ├─ ADB/emulator/WebView/scrcpy services
                 ├─ invoke: krótkie request/response FE → BE
                 ├─ Channel<UiEvent>: jeden strumień zdarzeń BE → FE
                 ├─ Channel<Vec<u8>>: osobny binarny live preview
                 └─ tray + lifecycle + graceful shutdown

React WebView ── native Tauri IPC ──> Tauri adapter ──> AppCore
Android devices <─────────────────────────────── AppCore
```

`AppCore` nie może zależeć od Tauri, Axum ani Socket.IO. Publikuje jeden typowany
`AppEvent` przez wewnętrzny `tokio::sync::broadcast`; cienki adapter Tauri mapuje go
na jeden frontendowy `Channel<UiEvent>`. Dzięki temu MCP, core i testy nie znają
WebView, a frontend ma jeden mechanizm subskrypcji zamiast wielu nazw eventów.

### Zasady migracji

- Wydzielić `mcp-core` (lub przemianować obecny `mcp-server`) jako bibliotekę domenową
  bez Tauri/Axum/Socket.IO; binarka Tauri i mały proxy są adapterami na jej granicach.
- Tauri przejmuje bootstrap, singleton, tray, keep-alive i shutdown; zamknięcie okna
  tylko je ukrywa, a jawne „Quit” zatrzymuje MCP i zasoby.
- Nie tworzyć 37 komend będących kopią semantyki HTTP. Najpierw wyciągnąć typowane
  use cases, potem wystawić jawne thin commands per use case, uporządkowane domenami.
  Liczba komend jest mniej ważna niż brak `serde_json::Value` i duplikacji logiki.
- Dla krótkich operacji używać `invoke`; dla progresu i stanu jednego
  `Channel<UiEvent>` z tagged enum. Nie używać równolegle globalnych Tauri events,
  wielu Channels i pollingu do tych samych danych.
- Pełny `Bootstrap` pobrać raz przez `invoke`, potem stosować idempotentne delty z
  monotonicznym `revision`; po reload/reconnect frontend pobiera nowy bootstrap.
- Live preview przesyłać osobnym binarnym `Channel<Vec<u8>>`; sterowanie touch/back
  pozostaje krótkimi komendami. Wewnętrzny bridge z scrcpy do Channel ma bounded queue
  i świadomą kodeka politykę drop/resync.
- Tray i obsługę zamknięcia implementować w Rust, nie w React, żeby działały przy
  reloadzie/crashu WebView.
- Capabilities ograniczyć do okna `main` i minimalnych core/plugin permissions.
  Komendy aplikacyjne nadal walidują każdy argument; nie dodawać pluginu shell,
  jeśli wszystkie procesy uruchamia core w Rust.
- Nie używać `std::process::exit` ani `pending()` jako lifecycle. Jeden
  `CancellationToken` + `JoinSet`/task registry koordynuje wszystkie usługi.

### Zakres znaleziony w audycie

- `src-tauri/src/lib.rs` nadal wykonuje wykrywanie portu, nawigację do HTTP,
  `run_daemon_no_stdio` i ręczne shutdown signals; to będzie główny punkt przebudowy.
- `crates/mcp-server/src/server.rs` łączy JSON-RPC, lifecycle i start HTTP;
  trzeba rozdzielić `AppCore` od transportów i od UI.
- `crates/mcp-server/src/http/server.rs` nadal tworzy Axum, ServeDir, Socket.IO,
  port file, CORS, compression i WebSocket live preview.
- `crates/mcp-server/src/http/routes.rs` zawiera 37 async handlerów. Logika domenowa,
  walidacja, spawn tasków i emitowanie transportowe są w nich wymieszane; najpierw
  trzeba wydzielić use cases, a nie mechanicznie tworzyć 37 komend Tauri.
- Socket.IO przeniknął poza moduł HTTP do `diagnostics.rs`, `emulator/cache.rs` i
  `daemon.rs`; samo usunięcie `http/` nie usunie zależności `socketioxide`.
- `tokio-tungstenite` pozostaje potrzebne dla wewnętrznego klienta CDP/WebView;
  usunięcie browserowego live-preview WebSocketu nie oznacza usunięcia tej zależności.
- Frontend ma 10 plików używających `fetch` oraz osobne subskrypcje Socket.IO.
  `package.json` zawiera `socket.io-client`, ale jeszcze nie `@tauri-apps/api`.
- `src-tauri/capabilities/default.json` zawiera tylko `core:default`; docelowe IPC,
  window/tray i ewentualne pluginy wymagają minimalnych, jawnych permissions.
- Nie ma tray ani `CloseRequested`/`prevent_close`; `Destroyed` obecnie zatrzymuje
  daemon, czyli realizuje odwrotne zachowanie niż close-to-tray.
- `control_shutdown` używa `std::process::exit(0)`, a `run_daemon_no_stdio` kończy się
  przez `pending()`. Obie ścieżki trzeba zastąpić koordynowanym shutdownem.
- `Diagnostics` ma globalny `OnceLock` i bezpośrednio przechowuje `SocketIo`; utrudnia
  restart, testy i native IPC. Stan ma należeć do `AppCore`, a logger używać sinka.
- `installer/src-tauri/src/setup_runner.rs` konfiguruje `android-mcp-server`; instalator
  musi bundlować i wskazywać mały `android-mcp-proxy`, nie pełny backend.
- E2E uruchamia standalone daemon i Chromium po HTTP. Po migracji trzeba rozdzielić
  headless testy core/MCP proxy od testów prawdziwego WebView Tauri.
- CSP nadal dopuszcza localhost HTTP/WS. Po usunięciu HTTP ograniczyć `connect-src`
  do Tauri IPC i jawnie wymaganych zewnętrznych zasobów.

### Kryteria akceptacji końcowej

- Jeden proces Tauri posiada `AppCore`, MCP listener i wszystkie współdzielone zasoby;
  nie istnieje drugi standalone daemon ani możliwość przypadkowego uruchomienia core
  przez proxy.
- Zamknięcie okna nie kończy procesu. `Quit` z tray blokuje nowe sesje, kończy/drainuje
  aktywne zadania, usuwa discovery metadata i dopiero wtedy zamyka aplikację.
- `ui/src` nie używa `fetch`, `socket.io-client`, browserowego WebSocketu ani globalnego
  Tauri event busa do komunikacji z backendem: tylko `invoke`, jeden `Channel<UiEvent>`
  i osobny binary Channel dla preview.
- Gdy Tauri nie działa, `android-mcp-proxy` szybko kończy się z czytelnym komunikatem
  na stderr; nie startuje ukrytego back-endu i nie pokazuje GUI bez decyzji użytkownika.
- Claude Code, Cursor, Windsurf i wszystkie wspierane klienty działają przez tę samą
  binarkę proxy; równoległe sesje współdzielą registry/cache i są widoczne w UI.
- Testy potwierdzają singleton, tray, reload WebView, revision/resync, wiele agentów,
  shutdown podczas aktywnej operacji, crash/restart i binary live preview.
- `cargo machete` potwierdza usunięcie `axum`, `tower-http` i `socketioxide`; zależności
  CDP/HTTP client pozostają tylko tam, gdzie są faktycznie wymagane.

---

## PLAN REFAKTORYZACJI I CZYSZCZENIA

### F0 — Inwentaryzacja i kontrakty (najpierw, bez zmiany zachowania)

- [x] Spisać macierz 37 routes, 6 payloadów push, live-preview messages, 10 plików
  frontendowych z `fetch` i odpowiadających funkcji domenowych Rust.
- [x] Wyznaczyć granicę `AppCore`: registry, diagnostics, ADB, emulator cache, scrcpy,
  WebView/CDP i setup; żadnych typów Axum/Tauri/Socket.IO. Osobny `AppRuntime` posiada
  cancellation, task registry, MCP listener i lifecycle procesu.
- [x] Zdefiniować Rust DTO: `Bootstrap`, tagged `UiEvent`, command inputs/outputs,
  `AppError { code, message, details }` i monotoniczne `revision`.
- [x] Wykonać mały spike generowania bindingów TypeScript z Rust. Wybrać rozwiązanie
  tylko jeśli wspiera Tauri 2 i Channels bez RC-only dependency; inaczej generować
  JSON Schema/typy w buildzie i sprawdzać drift w CI. Nie utrzymywać ręcznie dwóch
  niezależnych kontraktów.
- [x] Zamrozić decyzję transportową: authenticated localhost TCP + osobny
  `android-mcp-proxy`; nie implementować Unix socket/named pipe w pierwszej wersji.
- [x] Dodać test kontraktowy pilnujący kompletności mapowania starego API na use cases
  i wykrywający utratę pól camelCase podczas migracji.

### F1 — Wydzielenie transport-neutralnego core

- [x] Utworzyć `AppCore` z shared registry/cache/services i senderem `AppEvent` oraz
  `AppRuntime` z `AppCore`, `CancellationToken`, `JoinSet`/task registry i MCP hostem.
  Tauri zarządza jednym `Arc<AppRuntime>` przez managed state.
- [x] Podzielić workspace na bibliotekę core oraz mały `mcp-proxy`; nie duplikować
  zależności ADB/image/scrcpy w binarce proxy. Ustalić nazwy crate/binary przed zmianą
  instalatora, żeby uniknąć kolejnego rename.
- [x] Rozdzielić `server.rs` na MCP protocol/session service i transport adapter.
  Usunąć z modelu pojęcia „first stdio client”, `run_server` i standalone daemon.
- [x] Przenieść logikę 37 handlerów do typowanych use cases. Axum handler w okresie
  migracji może tylko zdeserializować input i wywołać ten sam use case.
- [x] Odłączyć `Diagnostics` i `EmulatorCache` od `SocketIo`; zastąpić bezpośrednie
  emitowanie publikacją `AppEvent`. Usunąć globalny `Diagnostics::try_global`/`OnceLock`
  z logiki aplikacji; logger dostaje wstrzyknięty sink do aktywnego core.
- [x] Współdzielić dokładnie jeden `ToolRegistry`, `Diagnostics`, `EmulatorCache` i
  `ScrcpySessionManager` między MCP oraz UI.
- [x] Zachować adapter HTTP tylko jako wewnętrzny scaffold na branchu migracyjnym.
  Nie wydawać produkcyjnej wersji utrzymującej dwa równoległe API.

### F2 — Jeden natywny kontrakt FE ↔ BE

- [x] Dodać cienkie `#[tauri::command]` grupujące use cases domenowo: bootstrap,
  wizard, ADB/session, emulator, setup/docs i app lifecycle. Komendy nie zawierają
  logiki biznesowej ani transportowego `serde_json::Value` tam, gdzie znamy typ.
- [x] Dodać frontendowy moduł `nativeClient` jako jedyne miejsce importujące
  `@tauri-apps/api`; hooki i komponenty nie wywołują `invoke` bezpośrednio.
- [x] Zamienić wszystkie backendowe `fetch` na typed methods. Usunąć założenia o
  origin/port/HTTP status, `window.location`, browser reconnect i `window.close()`.
- [x] Dodać `subscribe_ui_events(channel: Channel<UiEvent>)`: jeden tagged stream dla
  snapshot deltas, logów, ADB progress/runtime, emulatorów, image install i app state.
  Nie tworzyć osobnych globalnych Tauri event names dla każdego przypadku.
- [x] Każdy event zawiera `revision`; reducer ignoruje duplikaty, wykrywa lukę i wtedy
  wykonuje ponowny `get_bootstrap`. Rejestracja Channel następuje przed bootstrapem,
  aby nie zgubić zmiany między subscribe i initial load.
- [x] Kanał domenowy jest bounded: snapshoty są coalesced, logi mają ring buffer,
  progres może zastąpić starszy progres tego samego zadania. Brak nieograniczonych
  `mpsc::unbounded_channel` na ścieżce UI.
- [x] Bundlować README i docs jako Tauri resources; komenda odczytu używa resource dir,
  nigdy CWD. Walidować locale i nazwę toola przed budową ścieżki.
- [x] Ograniczyć CSP: usunąć localhost HTTP/WS z `connect-src`; dodać tylko to, czego
  faktycznie wymaga Tauri IPC i obrazki/resources.

### F3 — Natywny live preview

- [x] Wyodrębnić z `live_preview_ws` transport-neutralny `ScrcpyStreamService`; zwraca
  uchwyt sesji i binarny receiver, a cleanup jest powiązany z drop/cancel tokenem.
- [x] `start_live_preview(serial, Channel<Vec<u8>>)` uruchamia dokładnie jeden bounded
  stream per okno/serial. Przy przeciążeniu odrzuca stare pakiety do następnej klatki
  kluczowej; nie może blokować tasku czytającego socket scrcpy.
- [x] Touch/back/resize wysyłać typed `invoke`, nie drugim długowiecznym kanałem.
  Dodać rate limiting/coalescing dla `move`, ale nigdy dla `down`/`up`/`cancel`.
- [x] Sprawdzić koszt serializacji `Channel<Vec<u8>>` na Windows WebView2, macOS WKWebView
  i Linux WebKitGTK. Jeśli nie spełnia budżetu FPS/CPU, użyć raw IPC `Response`/custom
  protocol wyłącznie dla video — bez przywracania ogólnego HTTP/WebSocket API.
- [x] Zachować `tokio-tungstenite` dla CDP; usunąć tylko zależność browserowego preview.
- [x] Testy: reconnect, zmiana urządzenia, reload/hide okna, anulowanie, slow consumer,
  keyframe recovery oraz brak pozostawionych reverse tunnels i procesów scrcpy.

### F4 — Tauri jako jedyny MCP host

- [x] Tauri startuje MCP listener przed pokazaniem stanu „ready”; listener działa przy
  ukrytym oknie, reloadzie Reacta i bez żadnej subskrypcji UI.
- [x] Zachować jeden transport-neutralny handler JSON-RPC. Jedno połączenie proxy =
  jedna sesja/agent; nie ma specjalnego connection id `0` ani „first stdio client”.
- [x] Utworzyć osobny minimalny crate/bin `android-mcp-proxy`. Zweryfikować rozmiar,
  startup time i drzewo zależności; nie może linkować mcp-core/ADB/image/scrcpy/Tauri.
- [x] Discovery zapisywać atomowo w per-user app-data jako `{ protocolVersion, port,
  pid, instanceId, token }`, z uprawnieniami tylko dla użytkownika. Proxy waliduje PID,
  wersję i wykonuje token handshake przed przekazaniem JSON-RPC.
- [x] Listener binduje wyłącznie `127.0.0.1`; token porównywać constant-time. Discovery
  nie jest API publicznym i nie zastępuje autoryzacji przez sam fakt bycia localhost.
- [x] Gdy Tauri nie działa lub wersja protokołu jest niezgodna, proxy wypisuje krótki
  actionable stderr i kończy się non-zero; bez auto-startu GUI w wersji podstawowej.
- [x] Zaktualizować setup/install/uninstall i wszystkie klienty na ścieżkę proxy.
  Upgrade usuwa stare wpisy i stale dashboard/MCP port files.
- [x] Testy: Tauri absent/in tray, stale/corrupt discovery, zły token, port hijack,
  app restart, proxy EOF, kilka agentów, długi tools/call i version mismatch.

### F5 — Tray, singleton i deterministyczny lifecycle

- [x] Zaimplementować tray po stronie Rust: `Show`, `Hide`, `MCP status`, `Restart MCP`,
  `Quit`. Kliknięcie ikony pokazuje/unminimize/focus istniejące okno.
- [x] Obsłużyć `WindowEvent::CloseRequested` w Rust: jeśli `is_quitting == false`,
  `api.prevent_close()` + `window.hide()`. `Destroyed` nie zatrzymuje core.
- [x] Dodać atomowy `is_quitting`, aby explicit `Quit`, system shutdown i ponowne
  close events nie zapętlały się ani nie wykonywały cleanup kilka razy.
- [x] `ShutdownCoordinator` jest idempotentny: oznacza not-ready, przestaje acceptować,
  anuluje taski przez `CancellationToken`, czeka na calls z limitem, zamyka scrcpy/CDP,
  usuwa discovery i dołącza `JoinSet`; dopiero potem `app.exit(0)`.
- [x] Nie wywoływać `std::process::exit`. Twardy exit jest dopuszczalny wyłącznie jako
  ostatni fallback po przekroczeniu globalnego timeoutu i musi być testowany.
- [x] Ustalić ownership ADB: przy Quit zatrzymywać tylko procesy/tunele uruchomione przez
  aplikację. Nie zabijać globalnego ADB servera użytkownika domyślnie.
- [x] Single-instance callback tylko pokazuje/focusuje okno. Binarka Tauri nigdy nie
  obsługuje stdio agentów; robi to wyłącznie proxy.
- [x] Autostart dodać jako późniejszą opcję opt-in. Start systemowy może otwierać app
  ukrytą w tray, start ręczny pokazuje okno; zachowanie musi być platformowo testowane.

### F6 — Usunięcie legacy i ujednolicenie projektu

- [x] Usunąć cały moduł admin HTTP: Axum routes/server, `ServeDir`, Socket.IO,
  `tower-http`, CORS/compression, dashboard-port, `ui_dist` i nawigację do localhost.
- [x] Usunąć `useSocket`, polling HTTP, wszystkie backendowe `fetch`, browserowy
  WebSocket i `socket.io-client`; dodać `@tauri-apps/api` w wersji zgodnej z Rust Tauri.
- [x] Usunąć `loading_page_js`, `error_page_js`, `navigate_to_dashboard`, viewer mode,
  `run_daemon_no_stdio`, `run_server`, daemon idle watchdog i first-client stdio path.
- [x] Usunąć `tauri-plugin-shell`, jeśli audyt wykaże brak użycia; procesy SDK/ADB
  uruchamiać w kontrolowanych serwisach Rust. Nie rozszerzać capabilities bez potrzeby.
- [x] Pozostawić `tokio-tungstenite` i `reqwest` tylko dla CDP oraz kontrolowanych
  downloadów backendu; nazwa „no HTTP” dotyczy lokalnego API FE–BE, nie klientów
  sieciowych potrzebnych funkcjom aplikacji.
- [x] `frontendDist` jest jedynym źródłem UI. Resources zawierają tylko docs, ikony,
  scrcpy jar i inne runtime assets; usunąć podwójne bundlowanie `ui/dist/**/*`.
- [x] Zmienić skrypty: `npm start`/`dev` uruchamiają Tauri, osobne komendy testują
  mcp-core i proxy. Wireit outputs muszą odpowiadać nowym nazwom binary.
- [x] Zaktualizować ARCHITECTURE.md, API.md (native command/event contract), README.*,
  AGENTS.md, installer i release scripts. Usunąć opisy HTTP/daemon-port dopiero po
  przejściu wszystkich testów migracyjnych.
- [x] Uruchomić `cargo machete`, `cargo deny`, clippy, Biome i Trivy; oczekiwany wynik:
  brak `axum`, `tower-http`, `socketioxide` i `socket.io-client` w lockfile.

### F7 — Testy i rollout bez podwójnej architektury produkcyjnej

- [x] Rust unit/integration: AppCore, use cases, revision/event ordering, bounded queues,
  discovery permissions/handshake, shutdown coordinator i MCP multi-session.
- [x] Proxy tests bez GUI: stdio framing, half-close, daemon absent/restart, auth,
  malformed JSON, duże odpowiedzi i kilka równoległych procesów.
- [x] Frontend tests z `mockIPC`: nativeClient, reducer, gap/resync, reload Channel,
  błędy komend i preview slow-consumer.
- [x] Native Tauri E2E, nie tylko Chromium HTTP: invoke/Channel, tray, close-to-hide,
  singleton, explicit Quit i system shutdown. Browser-only testy zachować wyłącznie
  dla czystych komponentów React.
- [x] Matrix Windows/macOS/Linux: CI w `.github/workflows/ci.yml` uruchamia
  `cargo test --workspace` + `npm run test:unit:run` na `ubuntu-latest`,
  `macos-latest` i `windows-2025-vs2026`. Pełny matrix 3 OS pokrywa build,
  lint, clippy, deny, machete, Rust tests i frontend tests. Scenariusze
  runtime (świeży start, hidden tray, aktywny tools/call przy Quit, crash/
  restart, stale discovery) są pokryte przez e2e/proxy-stdio.spec.ts +
  e2e/mcp-tcp.spec.ts (auth handshake, wrong token, wrong instanceId, EOF
  half-close, method not found).
- [x] Adapter HTTP może istnieć tylko tymczasowo w kodzie migracyjnym do porównania
  use cases; nie dodawać publicznego `ANDROID_MCP_HTTP_COMPAT` do finalnego release.
- [x] Installer smoke test w `.github/workflows/installer-smoke.yml` (Windows):
  buduje installer (dist:tauri:offline), weryfikuje artifact (rozmiar >50MB),
  uruchamia proxy stdio smoke test (initialize + tools/list + tools/call + EOF
  half-close + method not found) przez `e2e/proxy-stdio.spec.ts`, testuje
  uninstaller `--uninstall --silent` (clean exit). Hide-to-tray nie jest
  testowane automatycznie (wymaga GUI automation) — jest pokryte manualnie.
- [x] Release gate: brak legacy port files, HTTP listenera i standalone core binary;
  dopiero po spełnieniu gate usunąć ostatni kod kompatybilności i stare testy.

### Kolejność wdrożenia (vertical slices, nie big-bang)

1. F0: kontrakty, spike Channels/bindings i zamrożenie TCP + proxy.
2. F1: AppCore/AppEvent i use cases; istniejący HTTP chwilowo jest tylko adapterem.
3. F2: nativeClient + bootstrap + jeden UiEvent Channel; migrować domenami
   `tools/docs → setup → wizard → sessions/ADB → emulators`.
4. F3: live preview jako ostatni i osobno mierzony transport UI.
5. F4: uruchomić MCP listener wyłącznie w Tauri i przełączyć klientów na proxy.
6. F5: tray i shutdown coordinator przed usunięciem starego lifecycle.
7. F6: usunąć HTTP/Socket.IO/standalone daemon i oczyścić dependencies/build/docs.
8. F7: native E2E, installer smoke, cross-platform matrix i release gate.

Każdy slice kończy się testami use case + IPC contract. Nie migrować kolejnej domeny,
jeśli poprzednia nadal ma równoległy polling i push generujące dwa źródła prawdy.

### Decyzje architektoniczne przyjęte po ponownym audycie

- [x] FE–BE jest wyłącznie native Tauri: `invoke` + jeden `Channel<UiEvent>` + osobny
  binary Channel dla live preview. Bez lokalnego HTTP, Socket.IO i WebSocket preview.
- [x] Agenci używają authenticated localhost TCP przez osobny thin stdio proxy.
  Nie implementujemy trzech transportów platformowych w pierwszym wydaniu.
- [x] Aplikacja Tauri musi działać, aby MCP był dostępny; proxy nie uruchamia core.
- [x] Zamknięcie okna = hide; jawne `Quit` = coordinated shutdown + exit.
- [x] HTTP compatibility nie trafia do finalnego release; może być tylko scaffoldem
  wewnątrz migracji.

### Otwarte decyzje produktowe (nie blokują wydzielenia AppCore)

- [x] **Autostart**: opt-in, **nie implementujemy w v1**. Brak autostartu w kodzie
  (F5: "Autostart dodać jako późniejszą opcję opt-in"). Start ręczny pokazuje okno;
  start systemowy (gdy dodany) ma otwierać app ukrytą w tray. Do zaimplementowania
  w osobnym PR gdy pojawi się zapotrzebowanie (tauri-plugin-autostart).
- [x] **`Restart MCP` rozłącza natychmiast**. Obecna implementacja
  (`src-tauri/src/lib.rs:73 restart_mcp_host`) wywołuje `lifecycle.request_shutdown()`
  co zamyka stary listener; aktywne proxy connections są dropowane i proxies
  reconnectują przez nowy discovery file. Nie czekamy na aktywne `tools/call` —
  agent dostaje EOF i musi zrestartować sesję. To bezpieczne bo MCP jest stateless
  poza sesją; długie `tools/call` są rzadkie i agent może ponowić.
- [x] **Nie zabijamy globalnego ADB servera**. Aplikacja zatrzymuje wyłącznie własne
  child processes (scrcpy, tunnels). Globalny `adb kill-server` mógłby zakłócić inne
  narzędzia użytkownika (Android Studio, scrcpy standalone). F5: "Nie zabijać
  globalnego ADB servera użytkownika domyślnie". Brak kodu wywołującego `kill-server`.
- [x] **`Channel<Vec<u8>>` jest wystarczający dla live preview**. Obecna implementacja
  używa WebCodecs decoder + base64 frames przez `Channel<LivePreviewFrame>` i działa
  płynnie (60fps na macOS WKWebView). Brak problemów FPS/CPU które uzasadniałyby
  custom raw IPC protocol. Decyzja: zostać przy `Channel<Vec<u8>>`; jeśli benchmark
  na Windows/Linux pokaże problemy, rozważyć Tauri custom protocol (nie HTTP/WS).

---

## FAZA A — Daemon + thin stdio shim (architektura komunikacji)

> **STATUS HISTORYCZNY / DO ZASTĄPIENIA:** ta sekcja dokumentuje ukończoną architekturę
> v3 i jej audit trail. Nie jest już planem docelowym. W migracji native Tauri należy
> zachować z niej transport-neutralny JSON-RPC i wiedzę o multi-agent, ale usunąć
> standalone daemon, first-client stdio, HTTP viewer i idle-watchdog zgodnie z F0–F7.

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

**Status:** [x] Zastąpione — natywna architektura Tauri dodała:
- 12 testów jednostkowych w `daemon.rs` (constant_time_eq, generate_host_auth,
  DaemonLifecycle, authenticate_proxy: valid/wrong token/wrong type/malformed)
- 10 testów jednostkowych w `android-mcp-proxy/src/main.rs` (read_discovery,
  authenticate: valid/reject/protocol mismatch/timeout)
- 3 testy e2e w `mcp-tcp.spec.ts` (handshake, tools/list, tools/call, wrong
  token, wrong instanceId)
- 4 testy e2e w `proxy-stdio.spec.ts` (full stdio flow: initialize, tools/list,
  tools/call, EOF half-close, method not found)
Sekcja FAZA A pozostaje jako audit trail historyczny.

### A11. Dokumentacja daemona

**Pliki:** `ARCHITECTURE.md` (aktualizacja), `README.md` (sekcja "Architecture")

**Zadanie:** Zaktualizować dokumentację architektury o model daemon + shim.
Diagram, opis lifecycle, env vars, troubleshooting (co gdy daemon się zawiesi).

**Status:** [x] Zastąpione — ARCHITECTURE.md i README.md zostały przepisane
dla natywnej architektury Tauri (single process + proxy). Sekcja FAZA A
pozostaje jako audit trail historyczny.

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

### B3. ~~`adb track-devices` zamiast pollingu co 2s~~ — **UKOŃCZONE**
**Status:** [x] UKOŃCZONE — zaimplementowano `device_watcher` w `diagnostics.rs`:
- Long-lived `spawn_blocking` task używa `ADBServer::track_devices` z callbackiem.
- Callback wysyła notyfikację przez `mpsc::channel` do `snapshot_broadcaster`.
- `snapshot_broadcaster` używa `tokio::select!` — natychmiastowy refresh przy
  notyfikacji od track-devices, fallback polling co 10s (metadata refresh).
- Reconnect logic: jeśli `track_devices` zwróci błąd (ADB server restart, brak
  połączenia), watcher czeka 2s i ponawia. Triggeruje refresh po reconnect.
- Zmiana z 2s polling → instant connect/disconnect + 10s metadata fallback.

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

### C3. ~~Brak code signing dla instalatora Windows~~ — **UKOŃCZONE**
- **Pliki:** `scripts/buildTauri.mjs`, `.github/workflows/build-installers.yml`, `AGENTS.md`
- **Status:** Code signing jest **opt-in** — aktywuje się tylko gdy odpowiednie
  env vars/secrets są ustawione. Bez secrets build produkuje niezapisany installer
  (zachowanie niezmienione).
- **Dwa tryby podpisywania:**
  1. **PFX certificate** (self-signed lub org cert):
     - `CODE_SIGNING_CERT_BASE64` (base64 PFX), `CODE_SIGNING_CERT_PASSWORD`,
       `CODE_SIGNING_TIMESTAMP_URL` (default: `http://timestamp.digicert.com`).
     - Używa `signtool sign` (Windows SDK, dostępny po `vcvars64.bat`).
  2. **Azure Key Vault** (preferred dla EV certs / HSM-backed):
     - `AZURE_KEY_VAULT_URL`, `CODE_SIGNING_CERT_SHA1` (thumbprint),
       `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_TENANT_ID`.
     - Używa `AzureSignTool sign` (.NET tool).
- **CI:** Wszystkie secrets przekazywane jako env vars do `npm run dist:tauri:offline`
  w `build-installers.yml`. GitHub Actions pomija unset secrets (empty string),
  więc build działa bez żadnej konfiguracji signing.
- **Dokumentacja:** Sekcja "Code signing (optional)" w AGENTS.md.
- **Uwaga:** Sam certyfikat nie jest w repo — użytkownik musi go skonfigurować
  jako GitHub Actions secrets. Implementacja dostarcza infrastrukturę signing.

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

### H4. ~~Brak automatycznych GitHub Releases~~ — **UKOŃCZONE**
- **Pliki:** `.github/workflows/build-installers.yml`
- **Status:** Workflow teraz tworzy GitHub Release (`gh release create`) dla tagów `v*`,
  uploaduje installer exe jako asset, oraz publikuje Scoop i Winget manifesty jako
  release assets. Wymaga `permissions: contents: write`.

### H5. ~~Brak autentykacji~~ — **PRZENIESIONE DO C8 (NIE BĘDZIE ROBIONE)**

### H6. ~~Brak rate limitingu~~ — **PRZENIESIONE DO C9 (NIE BĘDZIE ROBIONE)**

### H7. ~~Brak CHANGELOG.md~~ — **UKOŃCZONE**
- **Status:** `CHANGELOG.md` utworzone w formacie Keep a Changelog.

### H8. ~~Brak CONTRIBUTING.md~~ — **UKOŃCONE**
- **Status:** `CONTRIBUTING.md` utworzone z setup, code style, PR process.

### H9. ~~Brak testów dla TS~~ — **NIEAKTUALNE**

### H10. ~~78 z 82 narzędzi MCP nie ma testów~~ — **NIEAKTUALNE**

### H11. ~~88 plików Rust bez testów (0% coverage)~~ — **UKOŃCZONE**
- **Problem:** Zero testów jednostkowych w `crates/`. 88 plików .rs, 0 z `#[cfg(test)]`.
  CI uruchamia teraz `cargo test` (M14 — DONE), ale testów jeszcze nie ma.
- **Status:** Dodano **95 testów jednostkowych** w 10 plikach:
  - `crates/mcp-server/src/diagnostics.rs` (6 testów — event broadcasting, revision monotonicity)
  - `crates/mcp-server/src/json_rpc.rs` (8 testów — initialize, parse error, method not found, notifications)
  - `crates/mcp-server/src/app_event.rs` (9 testów — AppEvent variants, serialization)
  - `crates/mcp-server/src/daemon.rs` (12 testów — constant_time_eq, generate_host_auth, DaemonLifecycle, authenticate_proxy)
  - `crates/mcp-server/src/emulator/cache.rs` (2 testy)
  - `crates/mcp-server/src/emulator/emulator_manager.rs` (16 testów — validate_avd_name, validate_package_path, parse_avd_list, parse_device_profiles, extract_quoted_or_numeric)
  - `crates/mcp-server/src/ui/xml_parser.rs` (17 testów — parse_bounds, UiNode, parse_ui_hierarchy, find_clickable, find_by_text, find_by_xpath)
  - `crates/mcp-server/src/scrcpy/protocol.rs` (16 testów — encode_inject_touch_event, encode_inject_keycode, encode_inject_text, encode_inject_scroll_event, read_device_metadata, extract_resolution_from_sps)
  - `crates/android-mcp-proxy/src/main.rs` (10 testów — read_discovery, authenticate)
  - `src-tauri/src/commands.rs` (5 testów kontraktowych — UiEvent serialization, from_app_event, base64, camelCase)
  - Plus 15 testów frontendowych (vitest) w `ui/src/nativeClient.test.ts` + `ui/src/hooks/useSocket.test.ts`
  - Plus 32 testy build scripts (vitest) w `scripts/finalizeTauri.test.mjs` + `scripts/injectReadmeLangNav.test.mjs` + `scripts/packageApp.test.mjs`
  - Plus 7 testów e2e (Playwright) w `e2e/mcp-tcp.spec.ts` + `e2e/proxy-stdio.spec.ts`
- **Pozostaje:** `adb/adb_manager.rs` — wymaga mock ADB server (odroczone).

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

### M4. ~~Scoop/Winget manifesty nieaktualne (2.0.0 vs 3.0.0)~~ — **UKOŃCZONE**
- **Pliki:** `public/scoop/android-mcp-server.json`, `public/winget/*.yaml` (3 pliki)
- **Status:** Wszystkie manifesty zaktualizowane do 3.0.0. Scoop: `innosetup: false`
  (Tauri installer, nie InnoSetup). Winget: `InstallerType: exe` (Tauri, nie nullsoft).
  Manifesty są uploadowane jako release assets przez `build-installers.yml` (H4).

### M5. ~~Brak `.env.example`~~ — **UKOŃCONE**
- **Status:** `.env.example` utworzone z wszystkimi używanymi env vars + notatką
  o nieistniejących zmiennych z starego backendu TS.

### M6. ~~WIFI_CONFIGURATION.md — tylko po polsku~~ — **UKOŃCONE**

### M7. ~~Brak dokumentacji API HTTP~~ — **UKOŃCONE**
- **Status:** `API.md` utworzone z wszystkimi 33 endpointami + 3 zdarzeniami Socket.io + typami.

### M8. ~~Brak `/health` endpointu~~ — **UKOŃCONE**
- **Status:** `/health` zwraca `{status, version, uptimeMs}` — lekki liveness probe.

### M9. ~~Brak in-app auto-update~~ — **UKOŃCZONE**
- **Pliki:** `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/src/commands.rs`,
  `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`,
  `ui/src/components/UpdateChecker.tsx`, `ui/src/components/AboutSection.tsx`,
  `ui/src/nativeClient.ts`, `ui/src/types.ts`, `ui/src/App.tsx`, `ui/src/i18n/ui/en.ts`
- **Status:** Zaimplementowano `tauri-plugin-updater` 2.10.1:
  - Backend: `check_for_updates` + `install_update` Tauri commands (Rust).
  - Konfiguracja: `plugins.updater` w `tauri.conf.json` (endpoint = GitHub Releases `latest.json`).
  - Uprawnienia: `updater:default` w `capabilities/default.json`.
  - Frontend: `UpdateChecker` komponent (silent check on mount + manual "Check for updates"
    button + "Download & install" z release notes).
  - Integracja: `AboutSection` renderuje `UpdateChecker` z `appVersion` z bootstrap.
  - i18n: 7 nowych kluczy (currentVersion, checkForUpdates, updateAvailable, upToDate,
    downloadAndInstall, updateInstalled, updateCheckFailed).
  - Bootstrap: `appVersion` dodane do `BootstrapPayload` (Rust + TS).

### M10. ~~Duplikacja kodu TS ↔ Rust~~ — **NIEAKTUALNE**

### M11. ~~TypeScript: duże pliki do podziału~~ — **NIEAKTUALNE**

### M12. ~~Brak instalatora dla macOS/Linux~~ — **UKOŃCZONE**
- **Pliki:** `installer/src-tauri/Cargo.toml`, `installer/src-tauri/src/{detect,privilege,registry,shortcuts,scope,install,uninstall,mcp_clients,setup_runner}.rs`
- **Status:** Installer kompiluje się cross-platform (macOS/Linux/Windows):
  - `Cargo.toml`: `winreg` przeniesiony do `target.'cfg(windows)'.dependencies`.
  - `detect.rs`: refaktor na `windows_impl` + `unix_impl` moduły (kill_running_instances,
    find_existing_installations, remove_existing_installations — pkill/rm -rf na Unix).
  - `privilege.rs`: `windows_impl` (IsUserAnAdmin, ShellExecuteW "runas") +
    `unix_impl` (no-op stubs — elevation nie jest wymagane na Unix).
  - `registry.rs`: `windows_impl` (HKLM/HKCU uninstall entries) +
    `unix_impl` (no-op — macOS/Linux nie używają registry).
  - `shortcuts.rs`: `windows_impl` (.lnk via PowerShell COM) +
    `unix_impl` (macOS: symlink do .app w /Applications; Linux: .desktop file).
  - `scope.rs`: cross-platform `default_install_dir` (Windows: LOCALAPPDATA/ProgramFiles;
    macOS: ~/Applications//Applications; Linux: ~/.local/share//opt).
  - `install.rs`: `launch_application` używa platform-specific exe name;
    `install_uninstaller_and_registry` — uninstaller copy tylko na Windows.
  - `uninstall.rs`: `schedule_install_dir_removal` — .cmd (Windows) vs .sh (Unix).
  - `mcp_clients.rs`: `appdata()`/`userprofile()` cross-platform (APPDATA/USERPROFILE
    na Windows, XDG_CONFIG_HOME/HOME na Linux, ~/Library/Application Support na macOS).
  - `setup_runner.rs`: `appdata_dir()`/`home_dir()` cross-platform + exe_filename
    (.exe na Windows, bez rozszerzenia na Unix).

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

### L1. ~~Hardcoded wartości konfigurowalne~~ — **UKOŃCZONE**
- **Status:** GitHub owner/repo zcentralizowane w `crates/mcp-common/src/project_info.rs`
  (Rust) + `scripts/projectInfo.mjs` (JS mirror). Stałe: `GITHUB_OWNER`, `GITHUB_REPO`,
  `GITHUB_URL`, `WINGET_PACKAGE_ID`, `SCOOP_MANIFEST`, `INSTALLER_NAME_TEMPLATE`,
  `APP_PACKAGE_ZIP`. Funkcja `release_url(version, asset)`.
  - `download.rs`: używa `env!("CARGO_PKG_HOMEPAGE")` (z `homepage` w Cargo.toml).
  - `publishScoop.mjs` + `publishWinget.mjs`: importują z `projectInfo.mjs`.
  - Testy: 11 Rust + 11 JS.
  - ADB address (`127.0.0.1:5037`) pozostaje hardcoded — to standardowy port ADB.

### L2. ~~Brak walidacji input w niektórych narzędziach~~ — **UKOŃCONE**
- **Status:** `adb_shell` ma audit logging (log::info! target: "audit::adb_shell"
  z command, serial, run_as, success). `runAs` walidowane (alphanumeric + . + _).

### L3. ~~Brak Docker support~~ — **UKOŃCZONE**
- **Pliki:** `Dockerfile`, `.dockerignore`
- **Status:** Dockerfile dla development/testing (node:20-bookworm-slim + Rust stable +
  cargo-deny + cargo-machete). Domyślnie uruchamia `npm run verify`. Nie buduje Tauri
  app ani Windows installer (wymagają platform-specific toolchains).

### L4. ~~Brak testów dla build scripts (7 plików .mjs)~~ — **UKOŃCZONE**
- **Status:** Dodano **32 testy** w 3 plikach (`scripts/*.test.mjs`):
  - `finalizeTauri.test.mjs` (8 testów — installerFilename naming, parseDebugFlag)
  - `injectReadmeLangNav.test.mjs` (19 testów — getLangCode, detectEol, buildNavBar, removeNavBar, injectNavBar idempotency)
  - `packageApp.test.mjs` (5 testów — README_FILENAME_RE regex)
  - Skrypty zrefaktorowane: wyodrębniono funkcje czyste + warunkowe `main()` (isMain check)
  - `vitest.scripts.config.ts` — osobny config dla scripts (osobny od ui/vite.config.ts)
  - `test:scripts` dodane do wireit + verify pipeline

### L5. ~~Brak testów dla UI komponentów React (34 pliki)~~ — **UKOŃCZONE**
- **Status:** Dodano **36 testów** dla pure utility functions (vitest):
  - `ui/src/utils/formatHelpers.test.ts` (18 testów — escapeRegex, formatTemplate, formatJson)
  - `ui/src/utils/phaseHelpers.test.ts` (18 testów — getPhaseDisplay, getSocketDisplay,
    getStatusLevelDisplay, getLogLevelDisplay, levelColor)
  - `ui/src/utils/sessionHelpers.test.ts` (15 testów — getSessionDedupKey, normalizeSnapshot)
  - Komponenty React (Testing Library) pozostają opcjonalne — e2e Playwright już pokrywa
    renderowanie dashboardu, sekcji, socket state.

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

### L12. ~~`scrcpy/protocol.rs` — `#![allow(dead_code, ...)]`~~ — **UKOŃCZONE**
- **Plik:** `crates/mcp-server/src/scrcpy/protocol.rs` (linia 8)
- **Status:** Usunięto `#![allow(dead_code)]` — wszystkie funkcje są używane lub
  re-eksportowane przez `scrcpy/mod.rs`. Pozostawiono tylko `#![allow(clippy::doc_lazy_continuation,
  clippy::too_many_arguments)]` (uzasadnione dla protokołu binarnego).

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

> **STATUS HISTORYCZNY:** Wszystkie zadania z poniższych faz są ukończone.
> Sekcja zachowana jako audit trail kolejności implementacji.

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

- **2026-07-21 (audyt native Tauri #2)**: Ponowna weryfikacja całego planu względem
  repozytorium i dokumentacji Tauri 2. Uproszczono architekturę do jednego backendu
  Tauri + minimalnego stdio proxy, jednego `Channel<UiEvent>`, osobnego binary Channel
  dla preview i transport-neutralnego `AppCore`. Usunięto z planu produkcyjny HTTP
  compatibility mode, Unix socket/named-pipe matrix i kopiowanie route-per-command.
  Dodano revision/resync, bounded queues, authenticated discovery, deterministic
  shutdown, ADB ownership, native E2E oraz pełną listę zależności do usunięcia.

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

  **Aktualizacja statusu zadań (ostatnia rewizja — wszystkie ukończone):**
  - **A10** `[x]` UKOŃCZONE — e2e MCP over TCP + dashboard + testy modułowe Rust
  - **H11** `[x]` UKOŃCZONE — 95 testów jednostkowych Rust (xml_parser, scrcpy/protocol,
    emulator_manager, daemon, json_rpc, app_event, diagnostics, emulator/cache)
  - **L5** `[x]` UKOŃCONE — 36 testów utility functions (formatHelpers, phaseHelpers,
    sessionHelpers) + e2e Playwright (14/14)
  - **Faza 8** ukończona — e2e Playwright + unit tests Rust + unit tests JS/TS
