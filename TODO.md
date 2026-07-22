# TODO — Android UI MCP Server

Aktualny stan projektu po migracji do natywnej aplikacji Tauri v2.
Wszystkie zadania architektoniczne (F0–F7), faza daemon+shim (A1–A11),
event-driven delta updates (B1–B5) oraz audyt bezpieczeństwa (V1–V31, 116 bugów)
zostały ukończone.

Status: **100% Rust backend. Natywna aplikacja Tauri v2. Zero HTTP server, zero Socket.IO.**

---

## Ukończone — Architektura

- [x] Migracja do natywnej aplikacji Tauri v2 (single process, `AppRuntime`)
- [x] `android-mcp-proxy` — osobny thin crate (stdio ↔ authenticated localhost TCP)
- [x] Native Tauri IPC: `invoke` + `Channel<UiEvent>` + osobny `Channel<Vec<u8>>` dla live preview
- [x] `ui/src/nativeClient.ts` — jedyne miejsce importujące `@tauri-apps/api`
- [x] `ui/src/hooks/useSocket.ts` — subskrypcja `Channel<UiEvent>` + gap detection → resync
- [x] Tray zaimplementowany w Rust (`TrayIconBuilder`, Show/Hide/Restart MCP/Quit)
- [x] `CloseRequested` → hide; jawne `Quit` → coordinated shutdown przez `CancellationToken`
- [x] `AppRuntime.request_shutdown()` zamiast `std::process::exit`
- [x] Single-instance lock (`tauri-plugin-single-instance`)
- [x] Discovery file: `{ protocolVersion, port, pid, instanceId, token }` w per-user app-data
- [x] Listener binduje wyłącznie `127.0.0.1`; token porównywany constant-time
- [x] Proxy: krótki actionable stderr + non-zero exit gdy Tauri nie działa
- [x] Usunięty cały moduł HTTP: axum, tower-http, socketioxide, ServeDir, CORS, compression
- [x] Usunięty `socket.io-client`, browserowy WebSocket, wszystkie backendowe `fetch`
- [x] `tokio-tungstenite` zachowane tylko dla CDP; `reqwest` tylko dla downloadów
- [x] CSP ograniczone do Tauri IPC (brak localhost HTTP/WS w `connect-src`)

## Ukończone — Backend (82 MCP tools)

- [x] 22 narzędzi ADB (`adb_*`) — shell, install, screenshot, logcat, WiFi, port forwarding
- [x] 32 narzędzi UI (`ui_*`) — click, swipe, getTree, OCR, image matching, clipboard
- [x] 28 narzędzi Playwright/WebView (`pw_*`) — click, eval, React tree, scroll
- [x] `McpTool` trait — one struct = one file, file name = tool name (snake_case)
- [x] Centralna rejestracja w `crates/mcp-server/src/tools/registry.rs`
- [x] Per-serial `Mutex` dla 47 state-mutating tools (serializacja concurrent calls)
- [x] `Diagnostics` odłączone od Socket.IO — publikują `AppEvent` przez `tokio::sync::broadcast`
- [x] `EmulatorCache` odłączone od Socket.IO
- [x] Scrcpy: pełny protokół H.264 streaming + touch/back injection (u16 zgodnie z scrcpy 3.x)
- [x] OCR zaimplementowane (`tools/ui/ocr.rs`)
- [x] `ui_webview` z 14 komendami
- [x] `pw_getReactTree` — fast preflight gdy brak `__REACT_DEVTOOLS_GLOBAL_HOOK__`

## Ukończone — Frontend (React 19 + Ant Design 6)

- [x] `ui/src/` — React 19 serwowany przez Tauri WebView (nie HTTP)
- [x] `nativeClient.ts` — single import point dla `@tauri-apps/api` (`invoke` + `Channel`)
- [x] `useSocket.ts` — `NativeSocket` facade backed by `Channel<UiEvent>`
- [x] `LivePreviewSection.tsx` — native `Channel<Vec<u8>>` live preview (WebCodecs decoder)
- [x] i18n — 12 języków (~160 keys × 12, en = source of truth)
- [x] `UpdateChecker.tsx` — auto-update przez `tauri-plugin-updater`
- [x] Bootstrap pobrany raz przez `invoke`, potem idempotentne delty z monotonicznym `revision`
- [x] Reducer ignoruje duplikaty, wykrywa lukę → ponowny `get_bootstrap`
- [x] Bounded queues: snapshoty coalesced, logi ring buffer, progres zastępuje starszy

## Ukończone — Installer (Windows/macOS/Linux)

- [x] Custom Tauri/Rust installer w `installer/` (offline ~177 MB + online ~5 MB)
- [x] 5-step wizard: welcome → MCP clients → path → progress → finish
- [x] Detekcja i uninstall starych wersji (`detect.rs`, `uninstall.rs`)
- [x] MCP client config dla 10 klientów: claude-desktop, claude-code, cursor, windsurf,
  vscode, vscode-insiders, antigravity, codex, cline, roo-code
- [x] Shortcuts: Windows .lnk, macOS symlinks, Linux .desktop (`shortcuts.rs`)
- [x] Registry entries: HKLM/HKCU uninstall key (`registry.rs`)
- [x] Uninstaller: `--uninstall --silent` usuwa shortcuts, registry, MCP configs
- [x] SHA256 hash verification dla online downloadów
- [x] Code signing (opt-in): PFX via `signtool` + Azure Key Vault via `AzureSignTool`
- [x] Scoop manifest (`public/scoop/android-mcp-server.json`)
- [x] Winget manifest (`public/winget/marcinuliasz.AndroidMCPServer.yaml`)

## Ukończone — Testy

- [x] 89 Rust unit tests (diagnostics, json_rpc, app_event, daemon, emulator, xml_parser,
  scrcpy/protocol, android-mcp-proxy, commands)
- [x] 5 frontend test files (useSocket, nativeClient, formatHelpers, phaseHelpers, sessionHelpers)
- [x] 4 script test files (finalizeTauri, injectReadmeLangNav, packageApp, projectInfo)
- [x] 7 e2e tests (mcp-tcp: handshake/wrong token/wrong instanceId; proxy-stdio:
  initialize/tools list, tools/call, EOF half-close, unknown method)
- [x] Proxy tests bez GUI: stdio framing, half-close, daemon absent/restart, auth

## Ukończone — CI/CD

- [x] `.github/workflows/ci.yml` — 3 jobs:
  - `test`: ubuntu-latest + macos-latest matrix (build, lint, clippy, deny, machete, cargo test, vitest)
  - `test-windows`: windows-2025-vs2026 (same gates)
  - `security-reports`: Trivy JSON + HTML reports jako artifacts
- [x] `.github/workflows/installer-smoke.yml` — Windows installer smoke test
  (build offline installer, proxy stdio test, uninstaller `--uninstall --silent`)
- [x] `.github/workflows/rust-analysis.yml` — dylint (nightly-2026-04-16) + miri (nightly)
- [x] `.github/workflows/build-installers.yml` — GitHub Releases dla tagów `v*`
  + Scoop/Winget manifesty jako release assets

## Ukończone — Quality gates (Wireit, 13 tasków)

- [x] `npm run verify` — pełna weryfikacja (13 wireit tasków, content-hash caching)
- [x] `cargo:fmt` — cargo fmt --check
- [x] `cargo:clippy` — cargo clippy --workspace --all-targets -- -D warnings
- [x] `cargo:deny` — advisories, bans, licenses, sources
- [x] `cargo:machete` — unused dependencies detection
- [x] `biome:check` — lint + format (errors only, blocking gate)
- [x] `trivy:scan` — HIGH/CRITICAL CVE scan (`@b2bc-devkit/trivy-scan` wrapper)
- [x] `build:ui` — vite build (UI bundle)
- [x] `build:rust` — cargo build --release -p mcp-server -p android-mcp-proxy
- [x] `build:tauri` — cargo build --release -p android-ui-mcp-server-app
- [x] `build:installer` — cargo build --release --manifest-path installer/src-tauri
- [x] `test:unit` — vitest run (frontend unit tests)
- [x] `test:scripts` — vitest run (build script tests)
- [x] `readme-nav` — wstrzykiwanie nawigacji językowej do 12 README

## Ukończone — Benchmarks i profiling

- [x] Criterion CPU benchmarks (`crates/mcp-server/benches/xml_parser.rs`)
- [x] Gungraun instruction-count benchmarks (`benches/xml_parser_callgrind.rs`)
- [x] `npm run bench` / `bench:baseline` / `bench:compare`
- [x] `npm run bench:callgrind` / `bench:callgrind:baseline` / `bench:callgrind:compare`
- [x] `npm run profile:flamegraph` — CPU flamegraph (cargo-flamegraph)
- [x] `npm run profile:samply` — CPU sampling profiler (samply)
- [x] `npm run profile:dhat` — heap profiling (feature dhat-heap)
- [x] `npm run setup:rust-tools` — cross-platform bootstrap (cargo-deny, cargo-machete,
  cargo-dylint, dylint-link, cargo-flamegraph, samply, nightly toolchains)

## Ukończone — Dokumentacja

- [x] README.md + 11 zlokalizowanych README (ar, de, es, fr, hi, ja, ko, pl, pt, ru, zh)
- [x] AGENTS.md — notas dla AI agents (architektura, build, conventions)
- [x] ARCHITECTURE.md — opis architektury Tauri native
- [x] API.md — native command/event contract
- [x] CHANGELOG.md — format Keep a Changelog
- [x] CONTRIBUTING.md — setup, code style, PR process
- [x] WIFI_CONFIGURATION.md — konfiguracja WiFi
- [x] .env.example — wszystkie env vars
- [x] `docs/tools/` — 12 języków × 82 narzędzia = 984 pliki dokumentacji narzędzi
- [x] README i docs embedded w binarce przez `include_dir!`/`include_str!` (`embedded.rs`)
- [x] Fallback do angielskiego gdy zlokalizowana dokumentacja niedostępna

## Ukończone — Bezpieczeństwo

- [x] Audyt bezpieczeństwa V1–V31 (116 bugów naprawionych w 31 passach)
- [x] Command injection w `adb_shell` — naprawione (audit logging)
- [x] Path traversal w `install` — naprawione
- [x] Race conditions w scrcpy — naprawione
- [x] TOCTOU w `server_binary` — naprawione
- [x] Missing timeout w `reqwest` — naprawione (300s global cap)
- [x] Serde `rename_all = "camelCase"` — spójność FE ↔ BE
- [x] 0 clippy warnings, 0 biome errors, 0 trivy vulnerabilities
- [x] 0 TODO/FIXME w source code
- [x] 0 `any` types, 0 `@ts-ignore`, 0 `unsafe` (poza Win32 FFI)
- [x] 0 `unwrap()` bez guard, 0 unhandled promise rejections

## Ukończone — Decyzje produktowe

- [x] FE–BE wyłącznie native Tauri: `invoke` + `Channel<UiEvent>` + binary Channel dla preview
- [x] Agenci używają authenticated localhost TCP przez thin stdio proxy
- [x] Aplikacja Tauri musi działać, aby MCP był dostępny; proxy nie uruchamia core
- [x] Zamknięcie okna = hide; jawne `Quit` = coordinated shutdown + exit
- [x] `Restart MCP` rozłącza natychmiast (MCP stateless poza sesją)
- [x] Nie zabijamy globalnego ADB servera (tylko własne child processes)
- [x] `Channel<Vec<u8>>` wystarczający dla live preview (60fps na macOS WKWebView)
- [x] HTTP compatibility nie trafia do finalnego release
- [x] Brak autentykacji na localhost (decyzja: localhost-only wystarczające)
- [x] Brak rate limitingu na localhost (decyzja: localhost-only wystarczające)

---

## Odroczone / Opcjonalne (nie blokują v1)

- [ ] **Autostart** (opt-in) — `tauri-plugin-autostart`. Start systemowy otwiera app
  ukrytą w tray; start ręczny pokazuje okno. Do zaimplementowania gdy pojawi się
  zapotrzebowanie. Wymaga testów platformowych (Windows/macOS/Linux).
- [ ] **`adb/adb_manager.rs` tests** — wymaga mock ADB server. Odroczone.
- [ ] **Custom raw IPC protocol dla live preview** — tylko jeśli benchmark na
  Windows/Linux pokaże problemy FPS/CPU z `Channel<Vec<u8>>`. Rozważyć Tauri
  custom protocol (nie HTTP/WS).
- [ ] **Unix socket / named pipe transport** — zamiast localhost TCP. Nie
  implementujemy w v1 (TCP jest prostszy i jednakowy na wszystkich platformach).
  Rozważyć gdy wszystkie wspierane klienty zaoferują jeden wspólny transport.
