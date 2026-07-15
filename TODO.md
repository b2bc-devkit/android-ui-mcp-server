# TODO — Android UI MCP Server

Kompleksowa lista zadań do ukończenia projektu, wygenerowana na podstawie
głębokiej analizy 5 subagentów (kod, testy, dokumentacja, deployment, architektura).

Status: **TypeScript server jest funkcjonalny i kompletny. Rust server to port w toku.**

---

## KRYTYCZNE (Critical)

### C1. Rust: 28 narzędzi Playwright/WebView to placeholdery
- **Pliki:** `crates/mcp-server/src/tools/pw/*.rs` (28 plików)
- **Problem:** Wszystkie 28 narzędzi PW zwraca `"WebView CDP connection not yet established"`.
  Klient CDP (`cdp_client.rs`) jest zaimplementowany ale niepodłączony do narzędzi.
- **Rozwiązanie:** Zaimplementować device context management (odkrywanie CDP portów via ADB),
  podłączyć `PlaywrightController` do każdego narzędzia. Referencja: `src/playwright/controller.ts`.
- **Wpływ:** 34% narzędzi (28/82) nie działa w buildzie Rust.

### C2. Bezpieczeństwo: CORS wide open (`origin: '*'`)
- **Plik:** `src/index.ts:~4645`
- **Problem:** Socket.IO pozwala na połączenia z dowolnego originu.
- **Rozwiązanie:** Ograniczyć do `localhost` / `127.0.0.1` lub konfigurowalnej allowlisty.
- **Wpływ:** Każdy proces na maszynie może połączyć się z serwerem MCP.

### C3. Brak code signing dla instalatora Windows
- **Plik:** `installer/src-tauri/tauri.conf.json`
- **Problem:** Instalator nie jest podpisany → Windows SmartScreen ostrzega użytkowników.
- **Rozwiązanie:** Skonfigurować certyfikat code signing, dodać `signtool` do build process.
- **Wpływ:** Użytkownicy widzą "Windows protected your PC" przy instalacji.

### C4. TypeScript: `src/index.ts` monolit (6,036 linii)
- **Plik:** `src/index.ts`
- **Problem:** Jeden plik zawiera HTTP server, MCP stdio, wszystkie route'y, wizard,
  setup, emulator endpoints, kontrolę ADB, Socket.IO.
- **Rozwiązanie:** Podzielić na moduły:
  - `src/server/httpServer.ts` — konfiguracja HTTP
  - `src/server/mcpStdio.ts` — transport MCP stdio
  - `src/server/routes/wizard.ts` — endpointy wizard
  - `src/server/routes/control.ts` — stop/restart/shutdown
  - `src/server/routes/setup.ts` — setup detect/apply
  - `src/server/routes/emulators.ts` — endpointy emulatorów
  - `src/server/socket.ts` — Socket.IO setup
- **Wpływ:** Cold start, utrzymanie kodu, testowalność.

### C5. TypeScript: global mutable state
- **Pliki:** `src/adb/adbClient.ts:2100`, `src/index.ts:101,105,180-182`,
  `src/webview/chromeDevTools.ts:855`, `src/ui/uiAutomatorBridge.ts:577`,
  `src/tools/ui/WebviewTool.ts:11`, `src/tools/adb/HotReloadTool.ts:12,14`
- **Problem:** Moduł-level `let` zmienne (singletony, kolejki, cache) — race conditions,
  trudne testowanie.
- **Rozwiązanie:** Refaktor na dependency injection — `ServerContext` / `AppState` obiekt
  przekazywany przez tool execution.
- **Wpływ:** Testowalność, bezpieczeństwo wątków.

---

## WYSOKIE (High)

### H1. Rust: narzędzie OCR to placeholder
- **Plik:** `crates/mcp-server/src/tools/ui/ocr.rs:48,123-124`
- **Problem:** Zwraca `"OCR engine not yet implemented in Rust build"`.
- **Rozwiązanie:** Zintegrować `tesseract-rs` lub podobną bibliotekę OCR.
  Port z `src/tools/ui/OcrTool.ts` (używa tesseract.js).

### H2. Rust: narzędzie ui_webview to placeholder
- **Plik:** `crates/mcp-server/src/tools/ui/webview.rs:19,47-48`
- **Problem:** Zwraca `"WebView CDP bridge not yet wired up"`.
- **Rozwiązanie:** Podłączyć CDP bridge, portować dispatch logiki z `src/tools/ui/WebviewTool.ts`.

### H3. Rust: Scrcpy manager niekompletny
- **Plik:** `crates/mcp-server/src/scrcpy/manager.rs:35,45-46,64-69,73-75`
- **Problem:** `inject_touch` i `inject_back` zwracają błąd. Brak video stream channel.
- **Rozwiązanie:** Zaimplementować protokół scrcpy (H.264 streaming, control socket).
  Referencja: `src/scrcpy/scrcpyManager.ts` (TS, kompletne).

### H4. Brak automatycznych GitHub Releases
- **Pliki:** `.github/workflows/`
- **Problem:** `build-installers.yml` tylko uploaduje artefakty (7-dni retencja).
  Brak workflow release'owego.
- **Rozwiązanie:** Stworzyć release workflow triggerowany tagami `v*`:
  build → test → GitHub Release → npm publish → Scoop/Winget PR.

### H5. Brak autentykacji na serwerze HTTP
- **Plik:** `src/index.ts`
- **Problem:** Brak auth — każdy kto może dotrzeć do portu ma dostęp do UI i urządzeń.
- **Rozwiązanie:** Dodać opcjonalną autentykację (API key / token). Domyślnie localhost-only.

### H6. Brak rate limitingu
- **Plik:** `src/index.ts`
- **Problem:** Brak limitów na HTTP/WebSocket → podatność na DoS.
- **Rozwiązanie:** Dodać `express-rate-limit` lub odpowiednik.

### H7. Brak CHANGELOG.md
- **Problem:** Brak historii wersji.
- **Rozwiązanie:** Stworzyć `CHANGELOG.md` w formacie [Keep a Changelog](https://keepachangelog.com/).

### H8. Brak CONTRIBUTING.md
- **Problem:** Brak wytycznych dla contributorów.
- **Rozwiązanie:** Stworzyć `CONTRIBUTING.md` (setup, code style, commit conventions, PR process).

### H9. Brak testów dla krytycznych modułów TypeScript
- **Moduły bez testów:**
  - `src/adb/adbClient.ts` — protokół ADB (tylko helpery testowane)
  - `src/ui/uiAutomatorBridge.ts` — most UIAutomator2
  - `src/webview/chromeDevTools.ts` — most CDP
  - `src/playwright/controller.ts` — kontroler Playwright
  - `src/index.ts` — entry point serwera
- **Rozwiązanie:** Dodać unit testy z mockami (mock ADB server, mock CDP WebSocket).

### H10. 78 z 82 narzędzi MCP nie ma dedykowanych testów
- **Problem:** Tylko 4 narzędzia mają dedykowane testy (devices, pageInfo, click, getUiTree).
  Pozostałe 78 ma tylko smoke test coverage.
- **Rozwiązanie:** Priorytetyzować najczęściej używane: shell, install, screenshot,
  swipe, inputText, launchApp, waitForElement, eval, fill, scroll.

### H11. 84 pliki Rust bez testów
- **Problem:** Zero testów jednostkowych w crate'ach `mcp-server` i `mcp-common`.
- **Rozwiązanie:** Dodać testy dla: ADB manager, emulator manager, HTTP routes,
  mcp-common (detect, registry, shortcuts, scope).

---

## ŚREDNIE (Medium)

### M1. Rust: HTTP route placeholdery
- **Plik:** `crates/mcp-server/src/http/routes.rs:48,111,116,121,126,330`
- **Problem:** Endpointy control_stop, control_restart, control_download_adb,
  control_shutdown, WebSocket live-preview, README loading — zwracają placeholdery.
- **Rozwiązanie:** Portować logikę z TS `src/index.ts`.

### M2. Rust: Tauri port coordination
- **Plik:** `src-tauri/src/lib.rs:67-69`
- **Problem:** TODO — koordynacja portu między HTTP server a oknem Tauri.
- **Rozwiązanie:** Implementacja podobna do `electron/launcher.cjs` (port file).

### M3. Rust: emulator manager — brak detekcji Java 17+
- **Plik:** `crates/mcp-server/src/emulator/emulator_manager.rs`
- **Problem:** Brak detekcji Java (TS ma kompleksową detekcję w `emulatorManager.ts:118-206`).
- **Rozwiązanie:** Portować detekcję Java, cross-platform SDK discovery, walidację wersji.

### M4. Scoop/Winget manifesty nieaktualne (2.0.0 vs 3.0.0)
- **Pliki:** `public/scoop/android-mcp-server.json`, `public/winget/*.yaml`
- **Problem:** Wersja 2.0.0, hash `AUTO`, URL do starego release'u.
- **Rozwiązanie:** Uruchomić `npm run publish:scoop` i `npm run publish:winget`,
  złożyć PR do bucketów.

### M5. Brak `.env.example`
- **Problem:** 20+ zmiennych środowiskowych rozproszonych po kodzie, brak dokumentacji.
- **Rozwiązanie:** Stworzyć `.env.example` z wszystkimi env vars + komentarzami.
  Stworzyć `CONFIGURATION.md` z centralną dokumentacją.

### M6. WIFI_CONFIGURATION.md — tylko po polsku
- **Plik:** `WIFI_CONFIGURATION.md`
- **Problem:** Dokument konfiguracji WiFi tylko po polsku.
- **Rozwiązanie:** Zmienić nazwę na `WIFI_CONFIGURATION.pl.md`, stworzyć wersję angielską.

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

### M10. Duplikacja kodu TS ↔ Rust
- **Problem:** Aktywna migracja TS→Rust, obie codebase utrzymywane równolegle.
- **Rozwiązanie:** Udokumentować strategię migracji w AGENTS.md.
  Dodać testy paritetu (TS i Rust dają identyczne wyniki).
  Po ukończeniu Rust: deprekować TS.

### M11. TypeScript: duże pliki do podziału
- `src/adb/adbClient.ts` — 2,114 linii → podzielić na `client.ts`, `wifi.ts`, `mdns.ts`, `autoHeal.ts`
- `src/webview/chromeDevTools.ts` — 777 linii → podzielić na CDP client + high-level ops
- `src/tools/adb/AppLogsTool.ts` — 601 linii → ekstraktować log parsing
- `src/tools/registry.ts` — 521 linii → ekstraktować error redaction
- `src/emulator/emulatorManager.ts` — 644 linii → ekstraktować Java detection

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

### L4. Brak testów dla build scripts (15 plików .mjs)
- **Rozwiązanie:** Dodać podstawowe testy walidacyjne dla `buildTauri.mjs`, `packageElectron.mjs`.

### L5. Brak testów dla UI komponentów React (34 pliki)
- **Rozwiązanie:** Dodać React Testing Library testy dla kluczowych komponentów
  (Wizard, SessionsList, Header, Diagnostics).

### L6. Brak testów dla Electron launcher
- **Plik:** `electron/launcher.cjs`
- **Rozwiązanie:** Dodać testy single-instance lock, port file handling.

### L7. Brak ARCHITECTURE.md (user-facing)
- **Problem:** AGENTS.md jest wewnętrzne, brak user-facing opisu architektury.
- **Rozwiązanie:** Opcjonalnie stworzyć `ARCHITECTURE.md`.

---

## Podsumowanie statystyk

| Kategoria | Liczba zadań |
|-----------|-------------|
| Krytyczne | 5 |
| Wysokie | 11 |
| Średnie | 12 |
| Niskie | 7 |
| **Razem** | **35** |

## Rekomendowana kolejność

### Faza 1: Bezpieczeństwo (przed produkcją)
1. C2 — Ograniczyć CORS do localhost
2. H5 — Dodać autentykację (opcjonalną)
3. H6 — Dodać rate limiting
4. C3 — Code signing instalatora

### Faza 2: Dokończenie Rust port
1. C1 — Podłączyć CDP do 28 narzędzi PW
2. H1 — Implement OCR w Rust
3. H2 — Podłączyć ui_webview
4. H3 — Implement scrcpy protocol
5. M1 — Ukończyć HTTP routes
6. M2 — Tauri port coordination
7. M3 — Java detection w emulator manager

### Faza 3: Dokumentacja i release
1. H7 — CHANGELOG.md
2. H8 — CONTRIBUTING.md
3. M5 — .env.example + CONFIGURATION.md
4. M6 — WIFI_CONFIGURATION.md (angielska)
5. M7 — API.md
6. H4 — Automated GitHub Releases
7. M4 — Aktualizacja Scoop/Winget do 3.0.0

### Faza 4: Refaktor TypeScript
1. C4 — Podzielić `src/index.ts` (6,036 linii)
2. C5 — Eliminacja global mutable state
3. M11 — Podzielić duże pliki (adbClient, chromeDevTools, etc.)

### Faza 5: Testy
1. H9 — Testy krytycznych modułów (ADB, UIAutomator, CDP, Playwright)
2. H10 — Dedykowane testy dla 78 narzędzi
3. H11 — Rust unit testy
4. L5 — React component testy
5. L4, L6 — Build scripts + Electron testy

### Faza 6: Ulepszenia (opcjonalne)
1. M8 — Health endpoint + monitoring
2. M9 — In-app auto-update
3. M10 — Testy paritetu TS↔Rust
4. M12 — macOS/Linux installers
5. L3 — Docker support
