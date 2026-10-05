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

## Do zrobienia

### P0 — weryfikacja na prawdziwym urządzeniu lub emulatorze (nigdy nie robiona)
- [ ] Pierwsze połączenie: pobranie obu APK, `pm install` (Android 11+, 14+, MIUI/ColorOS z blokadą instalacji przez ADB), stany w widgecie: `installing → starting → running`.
- [ ] Czy instrumentacja uruchomiona przez `am instrument` bez `-w` przeżywa zamknięcie sesji shell `adb_client`. Jeśli nie: uruchomić przez `nohup`/`setsid` albo trzymać otwarty strumień shell w wątku roboczym.
- [ ] `forward` i odpowiedź `/status`, `POST /session` (capabilities) oraz `GET /session/:id/source` na realnym serwerze. Sprawdzić, czy tagi klas po normalizacji dają te same wyniki XPath co `uiautomator dump`.
- [ ] Konflikt z innymi klientami UiAutomator: Appium, Maestro, `uiautomator dump` w trakcie działania instrumentacji. Na części urządzeń `uiautomator dump` zwraca błąd, gdy działa inna instrumentacja, więc fallback może wymagać zatrzymania serwera.
- [ ] Odłączenie i ponowne podłączenie urządzenia, restart serwera ADB, kilka urządzeń naraz. Czy forward jest zwalniany, a wątek kończy pracę.
- [ ] `screencap -p` przez `shell_bytes`: czy dane binarne przechodzą bez zmian (brak translacji LF/CRLF na starszych urządzeniach bez protokołu shell v2). Porównać z fallbackiem i z `framebuffer()` używanym w `ui_ocr`.

### P1 — usprawnienia
- [ ] Po odłączeniu urządzenia lub zamknięciu aplikacji zwalniać forward (`forward --remove tcp:<port>`) i ewentualnie zatrzymywać instrumentację (`am force-stop`). Dziś wpis jest tylko usuwany z mapy.
- [ ] Pomiar czasu `dump_ui` przed i po (shell dump vs `/source`) oraz czasu screenshotu; wynik zapisać tutaj.
- [ ] Rozważyć użycie endpointów serwera UiAutomator2 także do akcji (`/element`, `/click`, `/actions`, `/screenshot`) zamiast `input tap` i `screencap`.
- [ ] Ustawienie w UI (Ant Design `Switch`) zamiast samej zmiennej env do wyłączania serwera dla każdego urządzenia lub globalnie. Do tego przycisk „Restart” w `UiAutomatorPopover`.
- [ ] Weryfikacja sumy kontrolnej (SHA-256) pobranych APK, tak jak przy jarze scrcpy, jeśli tam jest.
- [ ] Decyzja o `opt-level` (patrz pomiary). Ewentualnie `"s"` tylko dla instalatora, a `3` dla aplikacji.
- [ ] Naprawić środowisko testów `app_lib` na windows-gnu (`STATUS_ENTRYPOINT_NOT_FOUND`), np. brakująca DLL WebView2/`comctl32` v6 manifest dla binarki testowej.
- [ ] Rozważyć `RawValue` lub bezpośrednią serializację drzewa w `get_ui_tree`, żeby uniknąć `to_value` i drugiej serializacji w `json_rpc`.
- [ ] `parseLogsIncremental` w FE: po przesunięciu ringu traci wspólny prefiks. Po zmianie 4 zdarza się to tylko przy resyncu, ale można to zrobić inkrementalnie po offsetcie.
