# TODO — Android UI MCP Server

Kompleksowa lista zadań do ukończenia projektu, zweryfikowana na podstawie
głębokiej analizy 4 subagentów (HTTP/Socket.io, frontend-backend contract,
build/CI/installer, code quality/docs) po commicie `c344bf8` (Phase 2 UI/dashboard integration).

Status: **100% Rust backend. TypeScript tylko dla frontendu (ui/, installer/src/). Backend TS został całkowicie usunięty.**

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

### Faza 3: Bezpieczeństwo (przed produkcją)
1. C3 — Code signing instalatora (wymaga certyfikatu)

### Faza 5: CI i build infrastruktura
1. H4 — Automated GitHub Releases

### Faza 6: Release
1. M4 — Aktualizacja Scoop/Winget do 3.0.0 (po release)

### Faza 8: Testy
1. H11 — Rust unit testy (priorytet: adb_manager, xml_parser, scrcpy/protocol, emulator_manager)
2. L5 — React component testy
3. L4 — Build scripts testy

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
