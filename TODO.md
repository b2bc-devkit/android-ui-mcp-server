# TODO — przekazanie dla kolejnego agenta AI

Repo: `marcin-uliasz/android-ui-mcp-server`, branch `main`. Tauri v2 + Rust (`crates/mcp-server`, `src-tauri`) + React 19 / Ant Design 6 (`ui/`).
Ten plik zastępuje poprzedni `TODO.md`, w którym wszystkie zadania (F0–F7, A1–A11, B1–B5, V1–V31) były już zamknięte.

## Konwencje (przeczytaj najpierw)

- "Done" znaczy: `npm run verify` i `npm run test:e2e` (30 testów Playwright) przechodzą. Do tego `cargo test --workspace --no-fail-fast`, bo `verify` nie uruchamia `cargo test`.
- Commit: jedno zdanie opisu, bez prefiksów i trailerów, autor `Marcin Uliasz <marcin.uliasz@pm.me>`. Push przez repo-skill `.devin/skills/push`: najpierw rebase, potem push prosto do `origin/main`.
- Każda zmiana tekstu w UI wymaga aktualizacji wszystkich 12 locale w `ui/src/i18n/ui/*.ts` (ar, de, en, es, fr, hi, ja, ko, pl, pt, ru, zh).
- UI tylko z komponentów Ant Design, bez własnych rozwiązań tam, gdzie wystarczy standardowa biblioteka.
- Windows/Git Bash: shim `npm`/`npx` bywa zepsuty. Wtedy uruchamiaj `node <node>/node_modules/npm/bin/npm-cli.js run verify`. `npm run verify` wymaga istniejącego `installer/dist`, więc najpierw `npm run build` w `installer/`.
- Znany problem środowiska: `cargo test -p android-ui-mcp-server-app --lib` na toolchainie windows-gnu kończy się `STATUS_ENTRYPOINT_NOT_FOUND`, także bez mimalloc. Nie jest to regresja.

## Zrobione

### Runda 1 — commit 6f1b2c4
- `tools/registry.rs`: `phf::phf_set!` dla narzędzi mutujących. `ToolDefinition` budowane raz i trzymane jako `Arc` (posortowane). `ahash` w `HashMap`. `parking_lot::Mutex` dla `device_locks`.
- `json_rpc.rs`: wynik `tools/call` serializowany jednym compact `serde_json::to_string`.
- `scrcpy/manager.rs`: `ScrcpyVideoPacket.data: bytes::Bytes`, więc klonowanie dla każdego subskrybenta jest O(1). `parking_lot` w synchronicznych ścieżkach.
- `src-tauri/src/lib.rs`: `mimalloc` jako `#[global_allocator]`.
- `diagnostics.rs`: bufor logów jako `VecDeque` (ring). Jedyny regex BE stoi za `OnceLock`.
- FE: logi Diagnostics rysuje xterm.js, który i tak renderuje tylko widoczny viewport. Dlatego nie dodano `rc-virtual-list`.

### Runda 2 — commit „Add persistent per-device UiAutomator2 server…”
1. **Trwały serwer UiAutomator2 dla każdego urządzenia** — `crates/mcp-server/src/ui/uia2_server.rs` (+ `uia2_http.rs`)
   - Appium `appium-uiautomator2-server` v10.6.6 (Apache-2.0). APK pobierane do `~/.android-mcp-server/` przez wspólny helper `runtime_assets.rs` (plik tymczasowy z sufiksem PID + atomowy rename). Z tego samego helpera korzysta teraz jar scrcpy (`scrcpy/server_binary.rs`).
   - `UiAutomatorServers::reconcile(online)` wywołuje `diagnostics.rs`, gdy lista urządzeń w stanie `device` się zmieni. Dla nowego seriala (i przy kolejnych health-checkach / po backoffie) uruchamiany jest jednorazowy wątek roboczy `uia2-<serial>`. Wpis odłączonego urządzenia jest usuwany z mapy (`retain`), ale forward ADB nie jest jawnie zwalniany.
   - Kroki: `install_if_needed` (pakiet `io.appium.uiautomator2.server` i `.test`, instalacja tylko gdy brakuje lub wersja się różni; push do `/data/local/tmp` → `pm install`) → `start_instrumentation` (`am force-stop` + `am instrument -e disableAnalytics true …/androidx.test.runner.AndroidJUnitRunner`, bez `-w`) → `forward tcp:<wolny> tcp:6790` → `wait_ready` (`GET /status`, 30 s) → `POST /session` → sprawdzenie zdrowia co 30 s. Po błędzie backoff 5 s ×2, maksymalnie 300 s.
   - Stany `UiAutomatorState`: `stopped | installing | starting | running | error | disabled`. Env `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER` wyłącza całość (stan `disabled`).
   - `uia2_http.rs`: minimalny blokujący klient HTTP/1.1 po `TcpStream` (Content-Length, chunked, EOF), z testami.
2. **`UiAutomatorBridge::dump_ui()`** (`ui/ui_automator_bridge.rs`) najpierw pobiera `servers().page_source(serial)`, czyli `GET /session/:id/source`. XML Appium jest normalizowany do tagów `node` (`parse_server_hierarchy`), więc format `ui_get_ui_tree` i XPath `//node[...]` się nie zmieniają. Gdy serwer nie działa albo XML jest błędny, następuje fallback do `uiautomator dump`. Błąd sesji (np. `invalid session id`) oznacza wpis jako uszkodzony, a wątek roboczy go odtwarza.
3. **Status w UI**: `ActiveSession.ui_automator: Option<UiAutomatorStatus>` (`diagnostics.rs`, `sync_ui_automator_status`). FE: `ui/src/components/UiAutomatorPopover.tsx` obok `AdbInfoPopover` w nagłówku „Connected Devices” (`SessionsList.tsx`, `.sessions-header-widgets`) pokazuje zbiorczo „UiAutomator: N/M”, a w popoverze stan, wersję, port i błąd dla każdego urządzenia. Stan jest też w szczegółach sesji (`SessionRow.tsx`). Helpery w `ui/src/utils/uiAutomator.ts` (+ test). Test e2e jest w `e2e/ui-dashboard.spec.ts`.
4. **Snapshoty bez logów**: `Snapshot.logs: Option<Vec<String>>` ma `skip_serializing_if`. Zwykłe `emit_snapshot()` nie wysyła logów; idą tylko w bootstrapie i przy resyncu (`snapshot_from_inner(inner, include_logs)`). Linie logu nadal płyną przez `AppEvent::Log`. FE: `useUiEvents.ts` przekazuje `hasLogs`, a `App.tsx` i `useSnapshotFeed.ts` podmieniają bufor logów tylko wtedy, gdy `logs` jest tablicą.
5. **Parser XML** (`ui/xml_parser.rs`): encje są dekodowane (`unescape_value`: `&amp;`, `&quot;`, `&#10;`…), atrybuty trzymane w `Vec<(Box<str>, Box<str>)>` (kształt JSON bez zmian), `parse_bounds` nie alokuje. Bench `benches/xml_parser.rs` ma realistyczny dump z ok. 250 węzłami.
6. **Screenshot** (`tools/adb/screenshot.rs`): najpierw `AdbManager::shell_bytes("screencap -p")` do pamięci, ze sprawdzeniem sygnatury PNG i końcowego `IEND`. Jeśli to się nie uda, fallback do starej ścieżki: plik na urządzeniu → pull → odczyt → rm.
7. **ADB**: `AdbManager::shell` używa `String::from_utf8` z lossy fallbackiem (bez drugiej kopii). Ścieżka i PID hosta ADB są cache'owane w `ADB_HOST_INFO`, a `sysinfo` skanuje procesy ponownie dopiero, gdy PID zniknie.
8. **FE log merge** (`ui/src/hooks/useLogBuffer.ts`): `longestPrefixAtTail` używa KMP, O(n+m) zamiast O(n²). Testy porównują wynik z naiwną implementacją na losowych danych i robią stress test na 1000 linii.

### Pomiary (świadomie bez zmian w konfiguracji)
- `vendor-antd` (ok. 1,13 MB) z modulepreload: bez ręcznego chunka początkowy JS nadal ma ok. 1,535 MB, bo wszystkie komponenty antd są osiągalne z eager grafu. `manualChunks` zostaje bez zmian.
- `[profile.release] opt-level = "s"` vs `3`: exe aplikacji 12,4 MB vs 16,8 MB (+36%). Bench: parse bez zmian, wyszukiwanie po tekście ok. 18% szybsze, serializacja JSON ok. 2,4× szybsza. Decyzja należy do właściciela; na razie zostaje `"s"`.

### Weryfikacja rundy 2 (VM Windows, bez urządzenia)
fmt, `clippy --workspace --all-targets -D warnings`, `mcp-server` 122 testy, vitest 88, `npm run verify`, e2e 30/30 i `cargo bench --bench xml_parser` przechodzą. `app_lib` pada wyłącznie na znanym `STATUS_ENTRYPOINT_NOT_FOUND`.

### Runda 3 — weryfikacja na emulatorze + P1

Driver weryfikacyjny: `cargo run -p mcp-server --example uia2_live` (emulator-5554, Android 36.1 x86_64).

1. **Poprawki znalezione w trakcie weryfikacji** (`ui/uia2_server.rs`)
   - `reconcile()` nigdy nie oznaczał świeżo dodanego urządzenia jako „due”: `now` łapany na wejściu był wcześniejszy niż `next_attempt` z `Entry::new`. Wątek startował dopiero przy kolejnej zmianie listy urządzeń. Fix: świeży `Instant::now()` w gałęzi nie-Running.
   - `am instrument` **bez `-w`** startuje, ale `UiAutomation` jest po chwili rozłączany (jest własnością procesu `am`; gdy `am` kończy pracę, framework odcina połączenie). Efekt: `POST /session` → HTTP 500 `Got null UiAutomation from instrumentation` na stałe. Fix: `am instrument -w …` działa na dedykowanym wątku `uia2-am-<serial>` trzymającym otwarty strumień shell przez cały czas życia serwera; `stop_device_server` (force-stop) kończy też `am` i wątek sam się domyka.
   - Zombie-serwer: `/status` odpowiada, ale `UiAutomation` zdechł → `create_session` padł. Ścieżka reuse traktowała to jako zdrowe. Fix: reuse weryfikuje `/source` (`source_works`, 3 próby) — przy błędzie force-stop i czysty start.
   - `entry.port` zapisywany dopiero przy sukcesie → status `error` bez portu i forward nigdy nie zwalniany. Fix: port zapisywany od razu po `forward()`.
   - `create_session` po starcie instrumentacji potrafi przejściowo odpowiadać 500 → `create_session_retry` (5 prób × 1 s) zanim wątek zgłosi błąd.
2. **Akcje przez serwer** — `tap`/`swipe` przez `POST /session/:id/actions` (W3C pointer actions), screenshot przez `GET /session/:id/screenshot` (base64→PNG). Wszystko w `session_call` z jednokrotną rejestracją nowej sesji przy `invalid session id`; inne błędy HTTP → `mark_failed` → restart wątku. `UiAutomatorBridge` i `tools/{adb/screenshot,ui/screenshot_element,ui/screenshot_region,ui/find_by_image}` najpierw próbują serwer, potem fallback (`input tap`/`input swipe`; `screencap -p` przez `shell_bytes` → `framebuffer()` → plik+pull).
3. **Czyszczenie** — `stop_device_server`: `am force-stop` obu pakietów + `forward --remove tcp:<port>`; wołane przy `set_enabled(false)`, `reconcile` gdy urządzenie znika, `restart`, `stop_all` (wywołany w ścieżkach shutdown Tauri: tray quit + `commands.rs`).
4. **UI** — `UiAutomatorPopover`: `Switch` globalnego włączania (`uiautomator.enable`/`disable` → `ui_command`) i `Restart` per urządzenie (`uiautomator.restart`). `Snapshot.uiAutomatorEnabled`. 12 locale uzupełnione.
5. **SHA-256** — `runtime_assets::download_cached(url, expected_sha256)`: weryfikacja cache'u i każdego pobrania, skorumpowany plik kasowany i pobierany ponownie, mismatch po pobraniu = błąd. Hash'e zweryfikowane z GitHub API: server APK `8ff760a2…`, test APK `e6f72928…`, scrcpy jar `958f0944…` (`SHA256SUMS.txt` v3.1).
6. **`opt-level`** — `[profile.release] opt-level = 3` w głównym workspace (pomiary: +36% exe, ~2,4× szybsza serializacja JSON — gorąca ścieżka drzew UI i screenshotów). Instalator to osobny workspace — zostaje `"s"` tam.
7. **`parseLogsIncremental`** — KMP `longestPrefixMatch` (najdłuższy prefiks `logs` występujący gdziekolwiek w `cache.logs`, preferencja prawej strony przy remisie) w `useLogBuffer.ts` obok `longestPrefixAtTail`; stare podejście „pierwszy indeks `logs[0]`” trafiało na wcześniejszy duplikat po przesunięciu ringu i traciło reuse. Testy: duplikaty + marker-reuse.
8. **RawValue fast path** — `ToolResult.raw: Option<Box<RawValue>>` (serde_json `raw_value` włączone w workspace). `get_ui_tree` serializuje drzewo raz do `RawValue` zamiast `to_value` + druga serializacja; pozostałe konstruktory bez zmian (`..Default::default()` w literalach).

### Pomiary na emulatorze (Android 36.1, 320×640)
- Pierwszy start (pobranie+weryfikacja+install+instrument+sesja): ~15–25 s; kolejne starty: ~4–7 s.
- `GET /session/:id/source`: ~0,27–1,1 s (cold ~1 s, warm ~250–570 ms) vs shell `uiautomator dump + cat`: ~1,1–2,5 s.
- Screenshot serwer: ~1,1–1,5 s (PNG 182 kB) vs `screencap -p` przez `shell_bytes`: ~0,65–0,75 s (PNG 207 kB, sygnatura + dekodowanie OK — binaria przechodzą bez zmian na API 36).
- `dump_ui` fallback (serwer wyłączony): ~2,5 s.

### Bramki jakości po rundzie 3
- `npm install` (brak `react-resizable-panels` i stary oxlint 1.75 w `node_modules` — lockfile był OK, drzewo było niezsynchronizowane) → oxlint 1.83 + panels na miejscu.
- oxlint 1.83 wykrył 2 błędy `react-perf/jsx-no-new-function-as-prop` w `UiAutomatorPopover` → wydzielony `DeviceRow` z `useCallback` (konwencja jak `AgentAlert` w `AgentsList.tsx`).
- `npm run verify`: **wszystkie 13 skryptów zielone** (readme-nav, cargo:machete, cargo:deny, lint:check, cargo:clippy, test:scripts, cargo:fmt, trivy:scan, build:rust, build:ui, test:unit 94/94, build:tauri, build:installer).
- `npm run test:e2e`: **30/30**. Pierwszy przebieg 28/30 — 2 porażki środowiskowe (zostawiony emulator-5554 z weryfikacji UIA2, test oczekuje „No connected devices” + flake wizard pod obciążeniem); po ubiciu emulatora 10/10 w przeliczonych specyfikacjach.
- `cargo test --workspace --no-fail-fast`: 143 testy (mcp-server 122, mcp-common 10, android-mcp-proxy 4, app_lib 7) — 0 porażek.
- vitest (`test:unit:run`): 8 plików, 94 testy — wszystkie przechodzą.

### Weryfikacja rundy 3 (emulator-5554)
- Stany: `stopped → installing → starting → running` w widgecie; `pm install` przez `/data/local/tmp` + `pm install -r -t -g`.
- **Parzystość XPath 100 %**: 35/35 węzłów (tag|class|text|resource-id|bounds) identyczne między `/source` a `uiautomator dump`; `//node`, `//node[@clickable='true']`, `//node[@class='android.widget.TextView']` — te same liczby.
- **Konflikt**: gdy serwer trzyma `UiAutomation`, `uiautomator dump` w shelle jest `Killed` — serwer działa dalej. Wcześniejsze przebiegi pokazały też odwrotnie: dump może okroić `UiAutomation` serwera → `/source` pada na stałe → wykrywane przez `source_works` przy kolejnym reconcile i restartowane. Zachowanie zależy od urządzenia; fallback `dump_ui` nie jest dotknięty, bo działa tylko gdy serwer nie żyje.
- `adb kill-server` → forwardy giną (host-side), shell instrumentacji kończy się błędem, urządzenie wraca, `reconcile` wznawia `running`.
- `set_enabled(false)` → stan `disabled`, forward zdjęty, `ps` czyste, fallback shell działa; `set_enabled(true)` → `running` w ~6 s.
- `stop_all` → forward zdjęty + instrumentacja zatrzymana.
- Nieprzetestowane: fizyczne urządzenia, MIUI/ColorOS (blokada instalacji przez ADB), kilka urządzeń równolegle (na hoście był tylko jeden emulator), `screencap` na urządzeniach bez shell protocol v2.

### Środowisko
- `app_lib` (`cargo test -p android-ui-mcp-server-app --lib`): **7/7 przechodzi na MSVC** — `STATUS_ENTRYPOINT_NOT_FOUND` dotyczyło wyłącznie toolchainu windows-gnu, którego tu nie ma; uznane za problem środowiskowy, nie kodu.

## Do zrobienia

Wszystkie punkty P0/P1 zamknięte w rundzie 3 powyżej; bramki jakości (`npm run verify`, `npm run test:e2e` 30/30, `cargo test --workspace --no-fail-fast` 143, vitest 94) zielone — szczegóły w sekcji „Bramki jakości po rundzie 3”. Pozostałe ograniczenia środowiskowe wypisane powyżej (multi-device, MIUI/ColorOS, windows-gnu).
