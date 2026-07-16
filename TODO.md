# TODO — Android UI MCP Server

Kompleksowa lista zadań do ukończenia projektu, wygenerowana na podstawie
głębokiej analizy 5 subagentów (kod, testy, dokumentacja, deployment, architektura).

Status: **100% Rust backend. TypeScript tylko dla frontendu (ui/, installer/src/). Backend TS został całkowicie usunięty.**

---

## KRYTYCZNE (Critical)

### C1. ~~Rust: 28 narzędzi Playwright/WebView to placeholdery~~ — **UKOŃCZONE**
- **Status:** Wszystkie 28 narzędzi PW używa `PlaywrightController` via `WebViewSession`.

### C2. ~~Bezpieczeństwo: CORS wide open (`CorsLayer::permissive()`)~~ — **UKOŃCZONE**
- **Plik:** `crates/mcp-server/src/http/server.rs:105`
- **Status:** CORS ograniczony do `localhost` / `127.0.0.1` oraz `tauri://` origins.

### C3. Brak code signing dla instalatora Windows
- **Plik:** `installer/src-tauri/tauri.conf.json`
- **Problem:** Instalator nie jest podpisany → Windows SmartScreen ostrzega użytkowników.
- **Rozwiązanie:** Skonfigurować certyfikat code signing, dodać `signtool` do build process.
- **Wpływ:** Użytkownicy widzą "Windows protected your PC" przy instalacji.

### C4. ~~TypeScript: `src/index.ts` monolit (6,036 linii)~~ — **NIEAKTUALNE**
- **Status:** Backend TS został całkowicie usunięty. Serwer jest teraz w 100% Rust (`crates/mcp-server/`).

### C5. ~~TypeScript: global mutable state~~ — **NIEAKTUALNE**
- **Status:** Backend TS został całkowicie usunięty. Rust używa `AppState` (axum) i `ToolRegistry`.

### C6. ~~Socket.io nie emituje zdarzeń diagnostycznych~~ — **UKOŃCZONE**
- **Pliki:** `crates/mcp-server/src/diagnostics.rs`, `crates/mcp-server/src/http/server.rs`, `ui/src/hooks/useSocket.ts`
- **Status:** Moduł `diagnostics.rs` odpowiada za stan diagnostyczny, przechwytywanie logów oraz emisję
  zdarzeń `diagnostic-snapshot` (co 2s) i `diagnostic-log` przez Socket.io. Format zgodny z `ui/src/types.ts`.

### C7. ~~Bootstrap payload — niezgodność nazw pól z frontendem~~ — **UKOŃCZONE**
- **Plik:** `crates/mcp-server/src/diagnostics.rs` (handler `GET /bootstrap` w `routes.rs`)
- **Status:** `build_bootstrap_payload()` zwraca dokładny kształt oczekiwany przez frontend:
  `qrImageDataUrl`, `serviceName`, `adb`, `diagnostics` (zgodne z `BootstrapPayload` w `ui/src/types.ts`).

### C8. ~~Brakujące endpointy HTTP wywoływane przez frontend~~ — **UKOŃCZONE**
- **Plik:** `crates/mcp-server/src/http/routes.rs`, `crates/mcp-server/src/http/server.rs`
- **Status:** Dodano handlery:
  - `GET /status` — zwraca snapshot diagnostyczny
  - `POST /control/log/clear` — czyści bufor logów
  - `POST /control/session/kill-no-reconnect` — zabija sesję i oznacza ją jako disconnected
  - `POST /control/session/reconnect-endpoint` — przywraca połączenie do zapisanego endpointu

### C9. ~~Niezgodność parametrów emulatora (imagePath vs package)~~ — **UKOŃCZONE**
- **Pliki:** `crates/mcp-server/src/http/routes.rs`
- **Status:** Handlery emulatora (`POST /emulators/images` oraz `POST /emulators`) akceptują zarówno `package` jak i `imagePath`. Kreator wysyłający `imagePath` działa poprawnie.

### C10. ~~Brak skryptu generującego `app-package.zip` dla offline installera~~ — **UKOŃCZONE**
- **Pliki:** `scripts/packageApp.mjs`, `package.json`
- **Status:** Skrypt `scripts/packageApp.mjs` buduje główną aplikację Tauri (`android-ui-mcp-server-app`) oraz pakuje ją z `ui/dist/` do `installer/src-tauri/resources/app-package.zip`. Wbudowany w pipeline `dist:tauri:offline` i `dist:tauri:fast`.

---

## WYSOKIE (High)

### H1. ~~Rust: narzędzie OCR to placeholder~~ — **UKOŃCZONE**
- **Status:** OCR zaimplementowane w `crates/mcp-server/src/tools/ui/ocr.rs` używając zewnętrznego binariów `tesseract`.

### H2. ~~Rust: narzędzie ui_webview to placeholder~~ — **UKOŃCZONE**
- **Status:** `ui_webview` zaimplementowane w `crates/mcp-server/src/tools/ui/webview.rs` z 14 komendami (list, connect, disconnect, querySelector, click, type, evaluate, getText, findByText, screenshot, getSource, navigate, getConsoleLog, clearConsoleLog).

### H3. ~~Rust: Scrcpy manager niekompletny~~ — **UKOŃCZONE**
- **Status:** Scrcpy zaimplementowane w `crates/mcp-server/src/scrcpy/` (manager.rs, protocol.rs, server_binary.rs). Pełny protokół H.264 streaming + touch/back injection via ADB reverse tunnel.

### H4. Brak automatycznych GitHub Releases
- **Pliki:** `.github/workflows/`
- **Problem:** `build-installers.yml` tylko uploaduje artefakty (7-dni retencja).
  Brak workflow release'owego.
- **Rozwiązanie:** Stworzyć release workflow triggerowany tagami `v*`:
  build → test → GitHub Release → npm publish → Scoop/Winget PR.

### H5. Brak autentykacji na serwerze HTTP
- **Plik:** `crates/mcp-server/src/http/server.rs`
- **Problem:** Brak auth — każdy kto może dotrzeć do portu ma dostęp do UI i urządzeń.
- **Rozwiązanie:** Dodać opcjonalną autentykację (API key / token). Domyślnie localhost-only.

### H6. Brak rate limitingu
- **Plik:** `crates/mcp-server/src/http/server.rs`
- **Problem:** Brak limitów na HTTP/WebSocket → podatność na DoS.
- **Rozwiązanie:** Dodać tower middleware dla rate limitingu (np. `tower::limit` lub `governor`).

### H7. Brak CHANGELOG.md
- **Problem:** Brak historii wersji.
- **Rozwiązanie:** Stworzyć `CHANGELOG.md` w formacie [Keep a Changelog](https://keepachangelog.com/).

### H8. Brak CONTRIBUTING.md
- **Problem:** Brak wytycznych dla contributorów.
- **Rozwiązanie:** Stworzyć `CONTRIBUTING.md` (setup, code style, commit conventions, PR process).

### H9. ~~Brak testów dla krytycznych modułów TypeScript~~ — **NIEAKTUALNE**
- **Status:** Backend TS usunięty. Odpowiednikiem jest H11 — testy modułów Rust.

### H10. ~~78 z 82 narzędzi MCP nie ma dedykowanych testów~~ — **NIEAKTUALNE**
- **Status:** Testy TS usunięte z backendem. Odpowiednikiem jest H11 — testy narzędzi Rust.

### H11. ~108 plików Rust bez testów
- **Problem:** Zero testów jednostkowych w crate'ach `mcp-server` i `mcp-common`.
  (~108 plików .rs: 7 w mcp-common, ~101 w mcp-server)
- **Rozwiązanie:** Dodać testy dla: ADB manager, emulator manager, HTTP routes,
  mcp-common (detect, registry, shortcuts, scope).

### H12. ~~Stub endpointy HTTP~~ — **UKOŃCZONE**
- **Plik:** `crates/mcp-server/src/http/routes.rs`, `crates/mcp-server/src/http/server.rs`
- **Status:** Zaimplementowano logikę endpointów:
  - Wizard: `transport`, `pairing-method`, `pair-manual`, `connect`, `usb-connect`, `reset`
    (aktualizacja stanu diagnostycznego oraz wywołania `adb pair` / `AdbManager`).
  - Session control: `disconnect`, `reconnect`, `kill`, `quick-reconnect`, `agent/disconnect`,
    `kill-no-reconnect`, `reconnect-endpoint` — wszystkie współpracują z `AdbManager` i `Diagnostics`.
  - `GET /tools/{name}/docs` zwraca dokumentację narzędzia na podstawie `ToolRegistry`.

### H13. ~~`control_download_adb` — TODO w kodzie~~ — **UKOŃCZONE**
- **Pliki:** `crates/mcp-server/src/http/routes.rs`, `crates/mcp-server/src/adb/downloader.rs`
- **Status:** Zaimplementowano pobieranie platform-tools z Google dla bieżącej platformy, ekstrakcję zip
  do `%USERPROFILE%/.android-ui-mcp-server/adb` oraz start lokalnego serwera ADB z pobranego binaria.
  Postęp emitowany jest przez zdarzenie `adb-download-progress`.

---

## ŚREDNIE (Medium)

### M1. ~~Rust: HTTP route placeholdery~~ — **UKOŃCZONE (częściowo)**
- **Status:** Endpointy control_stop, control_restart, control_shutdown, live_preview_ws, readme
  zaimplementowane. Pozostałe endpointy — patrz H12 (stub endpoints) i C8 (brakujące endpointy).

### M2. ~~Rust: Tauri port coordination~~ — **UKOŃCZONE**
- **Status:** Port file zapisywany do `{tmpdir}/android-ui-mcp-server.dashboard-port` w `crates/mcp-server/src/http/server.rs`.

### M3. ~~Rust: emulator manager — brak detekcji Java 17+~~ — **UKOŃCZONE**
- **Status:** `find_java_17_plus()` zaimplementowane w `crates/mcp-server/src/emulator/emulator_manager.rs`. Wszystkie komendy avdmanager/sdkmanager/emulator ustawiają `JAVA_HOME`.

### M4. Scoop/Winget manifesty nieaktualne (2.0.0 vs 3.0.0)
- **Pliki:** `public/scoop/android-mcp-server.json`, `public/winget/*.yaml`
- **Problem:** Wersja 2.0.0, hash `AUTO`, URL do starego release'u.
- **Rozwiązanie:** Uruchomić `npm run publish:scoop` i `npm run publish:winget`,
  złożyć PR do bucketów.

### M5. Brak `.env.example`
- **Problem:** 20+ zmiennych środowiskowych rozproszonych po kodzie, brak dokumentacji.
- **Rozwiązanie:** Stworzyć `.env.example` z wszystkimi env vars + komentarzami.
  Stworzyć `CONFIGURATION.md` z centralną dokumentacją.

### M6. ~~WIFI_CONFIGURATION.md — tylko po polsku~~ — **UKOŃCZONE**
- **Status:** `WIFI_CONFIGURATION.md` to teraz wersja angielska (główna).
  `WIFI_CONFIGURATION.pl.md` to wersja polska. Wszystkie komendy `node dist/index.js` → `android-mcp-server`.

### M7. Brak dokumentacji API HTTP
- **Problem:** Brak `API.md` / OpenAPI spec dla endpointów HTTP serwera.
- **Rozwiązanie:** Stworzyć `API.md` dokumentujące wszystkie endpointy z request/response schemas.

### M8. Brak crash reporting / monitoring
- **Problem:** Brak Sentry/analytics, brak endpointu `/health` (jest tylko `/status`).
- **Rozwiązanie:** Dodać `/health` endpoint (lightweight 200 OK).
  Opcjonalnie: Sentry dla crash reporting.

### M9. Brak in-app auto-update
- **Problem:** Aplikacja nie sprawdza aktualizacji.
- **Rozwiązanie:** Dodać sprawdzanie aktualizacji w admin UI (powiadomienie o nowej wersji).

### M10. ~~Duplikacja kodu TS ↔ Rust~~ — **NIEAKTUALNE**
- **Status:** Backend TS został całkowicie usunięty. Nie ma duplikacji — tylko Rust.

### M11. ~~TypeScript: duże pliki do podziału~~ — **NIEAKTUALNE**
- **Status:** Backend TS został całkowicie usunięty. Kod Rust jest już podzielony na moduły.

### M12. Brak instalatora dla macOS/Linux
- **Problem:** Tauri config targetuje tylko Windows.
- **Rozwiązanie:** Jeśli cross-platform jest w planach — dodać targety macOS/Linux do Tauri.

---

## NISKIE (Low)

### L1. Hardcoded wartości konfigurowalne
- ADB address (`127.0.0.1:5037`), timeouts (30s, 5s), porty — powinny być env vars.
- **Rozwiązanie:** Ekstraktować do konfiguracji z env vars.

### L2. Brak walidacji input w niektórych narzędziach
- **Problem:** Niektóre narzędzia nie walidują inputu kompleksowo.
- **Rozwiązanie:** Dodać walidację parametrów (sprawdzić wszystkie 82 narzędzia).

### L3. Brak Docker support
- **Problem:** Brak Dockerfile / docker-compose.
- **Rozwiązanie:** Dodać Dockerfile dla development/testing.

### L4. Brak testów dla build scripts (7 plików .mjs)
- **Rozwiązanie:** Dodać podstawowe testy walidacyjne dla `buildTauri.mjs`, `finalizeTauri.mjs`.

### L5. Brak testów dla UI komponentów React (34 pliki)
- **Rozwiązanie:** Dodać React Testing Library testy dla kluczowych komponentów
  (Wizard, SessionsList, Header, Diagnostics).

### L6. ~~Brak testów dla Electron launcher~~ — **NIEAKTUALNE**
- **Status:** Electron został usunięty. Tauri desktop app (`src-tauri/`) zastępuje Electron.

### L7. Brak ARCHITECTURE.md (user-facing)
- **Problem:** AGENTS.md jest wewnętrzne, brak user-facing opisu architektury.
- **Rozwiązanie:** Opcjonalnie stworzyć `ARCHITECTURE.md`.

### L8. `knip.json` w CI path triggers (nieistniejący plik)
- **Plik:** `.github/workflows/ci.yml` (linie 18, 33)
- **Problem:** `knip.json` został usunięty, ale CI nadal watchuje zmiany w tym pliku.
- **Rozwiązanie:** Usunąć dwie linie `- 'knip.json'` z path triggers.
- **Wpływ:** Kosmetyczne — nie powoduje błędów, tylko zbędny trigger.

---

## Podsumowanie statystyk (tylko aktywne zadania TODO)

| Kategoria | Aktywne | Ukończone | Nieaktualne |
|-----------|---------|-----------|-------------|
| Krytyczne | 1 (C3) | 7 (C1-C2, C6-C10) | 2 (C4, C5) |
| Wysokie | 6 (H4-H8, H11) | 5 (H1-H3, H12-H13) | 2 (H9, H10) |
| Średnie | 6 (M4, M5, M7-M9, M12) | 4 (M1, M2, M3, M6) | 2 (M10, M11) |
| Niskie | 7 (L1-L5, L7, L8) | 0 | 1 (L6) |
| **Razem** | **20** | **16** | **7** |

---

## Rekomendowana kolejność

### Faza 1: ~~Dokończenie Rust port~~ — **UKOŃCZONE**
- C1, H1, H2, H3, M1, M2, M3 — wszystkie zadania ukończone. Backend TS usunięty.

### Faza 2: ~~Naprawa integracji HTTP/Socket.io/frontend~~ — **UKOŃCZONA**
Wszystkie zadania fazy 2 zakończone:
- C6, C7, C8, C9, H12, H13 — zaimplementowane i przetestowane.
- Pozostaje C2 (CORS) w Fazie 3 i C10 w Fazie 4 (oba już ukończone w tej sesji).

### Faza 3: Bezpieczeństwo (przed produkcją)
1. ~~C2 — Ograniczyć CORS do localhost~~ — **UKOŃCZONE**
2. H5 — Dodać autentykację (opcjonalną)
3. H6 — Dodać rate limiting
4. C3 — Code signing instalatora

### Faza 4: Build infrastruktura
1. ~~C10 — Skrypt generujący `app-package.zip` (blokuje offline installer)~~ — **UKOŃCZONE**
2. L8 — Usunąć `knip.json` z CI path triggers

### Faza 5: Dokumentacja i release
1. H7 — CHANGELOG.md
2. H8 — CONTRIBUTING.md
3. M5 — .env.example + CONFIGURATION.md
4. M7 — API.md
5. H4 — Automated GitHub Releases
6. M4 — Aktualizacja Scoop/Winget do 3.0.0

### Faza 6: ~~Refaktor TypeScript~~ — **NIEAKTUALNE**
- C4, C5, M11 — backend TS usunięty. Nie ma czego refaktorować.

### Faza 7: Testy
1. H11 — Rust unit testy (ADB manager, emulator manager, HTTP routes, mcp-common)
2. L5 — React component testy
3. L4 — Build scripts testy

### Faza 8: Ulepszenia (opcjonalne)
1. M8 — Health endpoint + monitoring
2. M9 — In-app auto-update
3. M12 — macOS/Linux installers
4. L3 — Docker support
5. L1 — Hardcoded wartości konfigurowalne
6. L2 — Walidacja input
7. L7 — ARCHITECTURE.md

---

## SPRZĄTANIE (Cleanup po migracji TS→Rust)

### Już usunięte (ta sesja):
- [x] `.git-commit-msg.txt` — tymczasowy plik commit message
- [x] `eng.traineddata` — dane OCR tesseract.js (5.2MB), nieużywane (Rust używa zewnętrznego binariów `tesseract`)
- [x] `knip.json` — konfig knip (knip usunięty z package.json, nie ma TS backendu do analizy)
- [x] `circular-dependency-report` — pusty plik raportu
- [x] `public/npm/README.md` — guide publikacji npm (backend to Rust, nie npm)
- [x] `servers.json.example` — zaktualizowany: `node dist/index.js` → `android-mcp-server`
- [x] `README.md` — zaktualizowany: Architecture, Build, Tests, Tooling (Electron→Tauri, usunięto knip/vitest)
- [x] `scripts/generateIcons.mjs` — zaktualizowane komentarze (Electron→Tauri)
- [x] `AGENTS.md` — usunięta sekcja Knip

### ~~CL1. README tłumaczenia (11 plików) — aktualizacja Electron→Tauri~~ — **UKOŃCZONE**
- **Status:** Wszystkie 11 plików README zaktualizowane (ar, de, es, fr, hi, ja, ko, pl, pt, ru, zh). Sekcje Architecture/Build/Tests/Tooling zastąpione wersją Rust+Tauri. Sekcja Knip usunięta.

### ~~CL2. WIFI_CONFIGURATION.md — aktualizacja komend + tłumaczenie~~ — **UKOŃCZONE**
- **Status:** `WIFI_CONFIGURATION.md` to teraz wersja angielska (główna). `WIFI_CONFIGURATION.pl.md` to wersja polska. Wszystkie komendy `node dist/index.js` → `android-mcp-server`.

### ~~CL3. public/winget/README.md — referencja Electron~~ — **UKOŃCZONE**
- **Status:** Zaktualizowane na Tauri.

### CL4. Scoop/Winget manifesty — wersja 2.0.0 → 3.0.0
- **Pliki:** `public/scoop/android-mcp-server.json`, `public/winget/*.yaml`
- **Problem:** Wersja 2.0.0, hash `AUTO`, URL do starego release'u.
- **Rozwiązanie:** Uruchomić `npm run publish:scoop` i `npm run publish:winget` po utworzeniu release 3.0.0.
- **Uwaga:** Duplikat M4 — zadanie traktować jako jedno.

### ~~CL5. Rust dead code — nieużywane funkcje z `#[allow(dead_code)]`~~ — **UKOŃCZONE**
- **Status:**
  - `crates/mcp-server/src/ui/selector_engine.rs` — usunięto `xpath_query` (wrapper, `find_by_xpath` używany bezpośrednio)
  - `installer/src-tauri/src/download.rs` — usunięto `compute_file_sha256` + nieużywany import `Read`
  - `crates/mcp-server/src/scrcpy/manager.rs` — usunięto pole `local_port` (cleanup używa `serial`, nie portu)

### ~~CL6. release/ — stare artefakty buildu Electron~~ — **UKOŃCZONE**
- **Status:** `release/` usunięte (774.7MB zwolnione, gitignored).

### ~~CL7. .playwright-mcp/ — stare logi Playwright MCP~~ — **UKOŃCZONE**
- **Status:** `.playwright-mcp/` usunięte (1MB, gitignored).

### ~~CL8. TODO.md — pozostałe referencje do usuniętych plików TS~~ — **UKOŃCZONE**
- **Status:** Zaktualizowano C2 (`http/server.rs:158`), H5/H6 (`http/server.rs`), H9/H10 oznaczone NIEAKTUALNE.

---

## Audit log

- **2025-01-28**: Pełny audyt 5 subagentów (TS backend, MCP tools, Electron→Tauri, HTTP/Socket.io, TODO.md).
  Wynik: backend TS w 100% usunięty, 82/82 narzędzi zarejestrowanych (81 funkcjonalne),
  migracja Tauri 95% (brak skryptu app-package.zip), HTTP server ~60% kompletny
  (Socket.io bez zdarzeń diagnostycznych, bootstrap payload mismatch, 11 stub endpointów,
  4 brakujące endpointy, niezgodność parametrów emulatora).
  Dodano zadania: C6-C10, H12, H13, L8. Zaktualizowano M1 (częściowo ukończone),
  H11 (liczba plików 84→108), podsumowanie statystyk i rekomendowaną kolejność.

- **2026-07-16**: Implementacja i build Phase 2 + C2/C10.
  Ukończono C2 (CORS), C6-C10, H12, H13. Dodano moduł `diagnostics.rs` ze snapshotami
  i logami Socket.IO, poprawiono payload `/bootstrap`, dodano brakujące endpointy HTTP,
  zaimplementowano wizard/session control, pobieranie ADB (`downloader.rs`)
  oraz `scripts/packageApp.mjs` dla offline installera. Build `npm run build`,
  `cargo clippy --workspace`, `cargo test -p mcp-common -p mcp-server` oraz
  `npm run dist:tauri:fast` przechodzą pomyślnie przy użyciu VS 2026.
