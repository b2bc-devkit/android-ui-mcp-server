# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | **[Русский](README.ru.md)** | [中文](README.zh.md)
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

MCP-сервер для Android, автоматизирующий устройства Android через ADB и UIAutomator2.

Он предоставляет **83 MCP-инструмента** в четырёх категориях:

| Категория | Префикс | Количество | Описание |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | Связь с устройством через ADB (shell, install, screenshot, logcat, port forwarding, WiFi и т.д.) |
| UI | `ui_*` | 32 | UI-автоматизация через UIAutomator2 (click, swipe, getTree, OCR, image matching, clipboard и т.д.) |
| Playwright | `pw_*` | 28 | Автоматизация WebView через Chrome DevTools Protocol (click, eval, React tree, scroll и т.д.) |
| Diagnostics | `diag_*` | 1 | Самодиагностика сервера MCP (чтение внутренних журналов сервера — тот же поток, что в панели «Диагностика») |

## Архитектура

**Бэкенд на 100% Rust.** Каждый инструмент — это структура, реализующая трейт `McpTool` (см. `crates/mcp-server/src/tools/registry.rs`), в соответствии с соглашением: **одна структура = один файл**, имя файла = имя инструмента (snake_case), например `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── registry.rs           # Центральная регистрация всех инструментов
├── adb/                  # 22 инструмента ADB
├── ui/                   # 32 инструмента UI
└── pw/                   # 28 инструментов Playwright/WebView
```

Приложение представляет собой **нативное десктоп-приложение Tauri v2** — один процесс, владеющий всем состоянием бэкенда (MCP-листенер, ADB, кэш эмулятора, scrcpy, диагностика, реестр инструментов). AI-клиенты запускают маленький бинарный файл `android-mcp-proxy`, который соединяет stdio ↔ аутентифицированный localhost TCP с хостом Tauri. React-фронтенд общается с бэкендом исключительно через нативный IPC Tauri (`invoke` + `Channel<UiEvent>`) — без HTTP-сервера, без Socket.IO, без браузерного WebSocket.

### Админ-панель и i18n

Веб-интерфейс (админ-панель) находится в `ui/src/`. Это React 19 фронтенд, загружаемый WebView Tauri и связывающийся с Rust-бэкендом через нативный IPC.

```
ui/src/
├── App.tsx               # Корневой компонент — связывает хуки и компоненты
├── nativeClient.ts       # Single import point for @tauri-apps/api (invoke + Channel)
├── types.ts              # Общие типы (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Интернационализация (12 языков)
│   ├── index.ts          #   Агрегатор бандлов, t(), detectLocale()
│   ├── types.ts          #   Типы Locale, LocaleOption
│   └── ui/               #   UI-строки (~430 ключей × 12 языков, en = источник истины)
├── hooks/                # React-хуки (каждый state/logic в отдельном файле)
│   └── useUiEvents.ts      #   Subscribes to Channel<UiEvent> + gap detection → resync
├── components/           # UI-компоненты (один файл = один компонент)
│   └── LivePreviewSection.tsx # Native Channel<Vec<u8>> live preview (no WebSocket)
└── utils/                # Чистые вспомогательные функции (без зависимости от React)
```

### Tauri десктоп-приложение

Админ-панель работает в десктоп-приложении **Tauri v2**. Приложение Tauri и есть бэкенд — оно запускает MCP TCP-листенер, владеет всем общим состоянием (`AppRuntime`) и обслуживает React-фронтенд через нативный WebView Tauri. AI-клиенты запускают `android-mcp-proxy` (небольшой мост stdio ↔ TCP), который подключается к MCP-листенеру приложения Tauri через аутентифицированный localhost TCP. См. [ARCHITECTURE.md](ARCHITECTURE.md) для подробностей.

## Установка

### macOS (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # опционально: автозапуск при входе в систему
```

Формула устанавливает приложение в трее `android-ui-mcp-server` и
MCP-мост `android-mcp-proxy` в виде самостоятельных универсальных
бинарных файлов — пакета `.app` нет. Дистрибуция намеренно избегает
cask-пакетов: Homebrew переносит атрибуты карантина macOS на
исполняемые файлы, установленные через cask, из-за чего неподписанные
бинарные файлы зависали при прямом запуске (включая
`android-mcp-proxy`, запускаемый AI-клиентами). Бинарные файлы,
установленные формулой, не попадают в карантин. Переходите со снятого
с поддержки cask-пакета? Сначала выполните
`brew uninstall --cask android-ui-mcp-server`, а затем установите
формулу, как показано выше.

**Разрешение локальной сети.** Беспроводной отладке нужен доступ к LAN, а macOS приписывает каждое соединение — включая соединения запускаемого приложением сервера ADB — идентичности приложения. Бинарный файл несёт идентичность бандла, встроенную в исполняемый файл, поэтому при первом обращении к сети macOS может показать запрос «хочет получить доступ к устройствам в вашей локальной сети». Одобрите его один раз — разрешение привязано к идентификатору бандла и переживает обновления пакетного менеджера. Если запрос был отклонён или закрыт, сопряжение и подключение молча завершаются ошибкой «No route to host» — снова включите приложение в Системных настройках → Конфиденциальность и безопасность → Локальная сеть.

### Windows (Scoop)

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

Пакет устанавливает `android-ui-mcp-server.exe` и
`android-mcp-proxy.exe` рядом друг с другом и создаёт ярлык в меню
«Пуск» для приложения в трее. Требуется WebView2 Runtime, который
предустановлен в Windows 11 и в большинстве актуальных систем
Windows 10.
Первое подключение MCP-клиента автоматически запускает tray-приложение, если оно ещё не запущено; ярлык в меню «Пуск» нужен только для ручного открытия панели.
Пакет проиндексирован на [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false).

### Linux (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # опционально: автозапуск при входе в систему
```

Та же формула Homebrew обслуживает macOS и Linux. Бинарные файлы связываются
с системными библиотеками GTK/WebKit, поэтому сначала установите их пакетным
менеджером вашего дистрибутива — Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, Fedora:
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`. В Linux
`brew services` регистрирует пользовательский юнит systemd.

## Обновление и удаление

Приложение поддерживает себя в актуальном состоянии через пакетный
менеджер, которым оно было установлено. Верхняя панель показывает
установленную версию в виде небольшого чипа; при наведении на него
отображаются детали обновления. Когда выходит новый релиз, приложение
скачивает и подготавливает его в фоне, а чип превращается в кнопку
**Перезапустить для обновления**.

- **macOS/Linux:** проверка обновляет tap Homebrew и выполняет `brew upgrade`,
  пока приложение продолжает работать, поэтому перезапуск в новую версию
  происходит мгновенно.
- **Windows:** Scoop отказывается обновлять приложение, чьи процессы
  запущены, поэтому обновление применяется отдельным
  процессом-помощником во время перезапуска приложения — первый запуск
  после обновления может занять немного больше времени.

Тот же поповер также предлагает **Удалить** с обязательным
подтверждением. Приложение завершает работу, а отдельный
процесс-помощник полностью удаляет его: в macOS он сначала
останавливает сервис Homebrew, чтобы менеджер служб (launchd/systemd) не мог перезапустить
завершающееся приложение, затем удаляет формулу; в Windows он ждёт
завершения приложения, завершает оставшиеся процессы
`android-mcp-proxy` и выполняет `scoop uninstall`. Обе ветки также
удаляют каталог данных приложения. Записи конфигурации, которые другие
приложения (MCP-клиенты) создали для `android-mcp-proxy`, остаются
нетронутыми, потому что принадлежат этим приложениям.

## Постоянный сервер UiAutomator2

Для каждого подключённого устройства backend держит постоянно запущенный под инструментацией [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server) (v10.6.6). Инструменты `ui_*` (дерево UI, действия tap/swipe, скриншоты) обслуживаются им, пока он работает, и прозрачно откатываются на обычные команды `adb shell`, когда он недоступен.

- Оба APK сервера скачиваются один раз из GitHub Releases в `~/.android-mcp-server/`, проверяются по закреплённым дайджестам SHA-256 (как и JAR сервера scrcpy) и устанавливаются только при отсутствии или устаревании.
- Состояние по каждому устройству (`stopped / installing / starting / running / error / disabled`), версия сервера и локальный порт форварда отображаются в админ-панели — в виджетах заголовка **Подключённые устройства** (рядом с виджетами ADB и scrcpy) и в деталях каждой сессии.
- Функцию можно переключать во время работы (глобальный переключатель / перезапуск по устройству в поповере виджета) или отключить при старте через `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1`.

## Живой просмотр (scrcpy)

Админ-панель может отображать экран устройства по протоколу scrcpy v3.1: JAR сервера пушится на каждую сессию и стримит H.264 (до 768 px / 30 fps / 4 Мбит/с) через туннель ADB reverse, декодируемый во фронтенде через WebCodecs (`@yume-chan/scrcpy-decoder-webcodecs`). Касания инъецируются обратно через control-сокет scrcpy. Состояние трансляции по каждому устройству показывает виджет scrcpy в заголовке **Подключённые устройства**.

## Сборка

Все этапы сборки и шлюзы качества связаны через [Wireit](https://github.com/google/wireit) (оркестратор инкрементальной сборки от Google) с кэшированием по хешу содержимого — повторный запуск `npm run build` пропускает любые шаги, входные данные которых не изменились.

```
npm run verify             # ПОЛНАЯ проверка (кэшируется Wireit):
                            #   шлюзы качества (build) + release-сборки (rust, tauri)
npm run build              # только шлюзы качества:
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # только сборка бандла админ-панели UI (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (Rust-бэкенд)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (приложение Tauri)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### Шлюзы качества, профилирования и анализа Rust

```
npm run setup:rust-tools   # кроссплатформенный бутстрап — устанавливает все инструменты ниже
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, nightly-тулчейны для dylint/miri)

# Блокирующие шлюзы (запускаются через `npm run build` через Wireit):
npm run cargo:fmt          # cargo fmt --check (форматирование)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (advisories, bans, licenses, sources)
npm run cargo:machete      # cargo machete (неиспользуемые зависимости)

# Шлюзы только для nightly (отдельный CI-воркфлоу rust-analysis.yml):
npm run cargo:dylint       # кастомные линты компании (nightly-2026-10-15)
npm run cargo:miri         # обнаружение проблем безопасности памяти / UB (nightly)
npm run cargo:nightly      # оба: cargo:dylint + cargo:miri (кэшируется Wireit)

# Бенчмарки (по требованию):
npm run bench              # CPU-бенчмарки criterion
npm run bench:callgrind    # бенчмарки по подсчёту инструкций gungraun (Callgrind)

# Профилирование (по требованию):
npm run profile:flamegraph # CPU flamegraph
npm run profile:samply     # CPU сэмплирующий профайлер
npm run profile:dhat       # профилирование кучи (фича dhat-heap)
```

## Тесты

```
cargo test -p mcp-server    # unit-тесты Rust
npm run test:e2e            # build:rust (Wireit) + Playwright e2e-тесты
cargo run -p mcp-server --example uia2_live
                            # живая end-to-end проверка UiAutomator2 на подключённом
                            # устройстве/эмуляторе (serial как первый аргумент)
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # живая проверка сопряжения Wireless debugging на реальном
                            # устройстве; диалог сопряжения с шестизначным кодом должен быть открыт
```

Подробнее см. [AGENTS.md](AGENTS.md).

## Безопасность (сканирование CVE Trivy)

Проект использует [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) для запуска сканера уязвимостей [Trivy](https://aquasecurity.github.io/trivy/) от Aqua Security. `trivy-scan` загружает официальный бинарный файл Trivy для вашей ОС/процессора при первом использовании, проверяет его контрольную сумму SHA-256 и кеширует в каталоге пользовательского кеша. Ручная установка не требуется.

```
npm run trivy:scan  # сканирование HIGH/CRITICAL (табличный вывод); настраивается через trivy.yaml
```

В CI (`.github/workflows/ci.yml`) задача `test` запускает полную сборку Wireit, включая `trivy:scan` в качестве блокирующего шлюза, плюс `cargo fmt --check`, `cargo Clippy`, `cargo deny check`, `cargo machete` и `cargo test`. Отдельная задача `security-reports` генерирует отчёты JSON + HTML в виде артефактов.

## Библиотеки и инструменты

Проект построен на современном, ориентированном на CPU инструментарии. Ключевые библиотеки и инструменты:

| Инструмент | Версия | Роль |
|------|---------|------|
| [Rust](https://www.rust-lang.org/) | stable | Бэкенд (83 MCP-инструмента, хост Tauri, proxy, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Только фронтенд UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Сборщик админ-панели UI |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Кэширующий оркестратор сборки (связывает все шаги `npm run build` / `verify`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Сканирование CVE HIGH/CRITICAL (обёртка `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Десктоп-оболочка для админ-панели (заменяет Electron) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | Аудит зависимостей / лицензий / безопасности (шлюз Wireit) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | Обнаружение неиспользуемых зависимостей (шлюз Wireit) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | Кастомные линты компании (`tools/dylint/company_lints`, nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | Обнаружение проблем безопасности памяти / UB для `unsafe`-кода (nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | CPU-бенчмарки + обнаружение регрессий |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | Бенчмарки по подсчёту инструкций (детерминированные, без шума) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | CPU-профилирование (визуализация flamegraph) |
| [samply](https://github.com/mstange/samply) | 0.13.x | CPU сэмплирующий профайлер |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | Профилирование кучи + анализ мест выделения памяти |


## Настройка WiFi при запуске

- Интерактивный мастер настройки WiFi доступен в панели администрирования (Tauri app).
- Сопряжение и подключение выполняются через мастер в интерфейсе — переменные окружения не требуются.

Подробнее см. [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md).

## Выбор устройства (`serial`)

Инструменты, выполняющие команды на устройстве, поддерживают необязательное поле `serial`.

### Поведение

- если указан `serial` → команда направлена на указанное устройство,
- если `serial` опущен и есть ровно 1 `device` → сервер выбирает его автоматически,
- если `serial` опущен и есть более 1 `device` → сервер возвращает понятную ошибку со списком серийных номеров и примером.

Пример ошибки:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

Выполняет команду в контексте UID приложения через `run-as`.

### Параметры

- `packageName` (обязательный) — например `com.example.myapp`
- `command` (обязательный) — shell-команда, выполняемая под `run-as`
- `serial` (необязательный) — целевое устройство

### Пример использования

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
}
```

### Требования `run-as`

- приложение должно быть установлено,
- приложение должно поддерживать `run-as` (debuggable),
- команда выполняется через `sh -c` (поддерживает перенаправления, `;`, `|` и т.д.).

## Инструменты WebView и Playwright/React (`pw_*`)

Инструменты Playwright/React для WebView работают на активном CDP-подключении.

### Обработка подключения

- если нет активного подключения и обнаружен ровно **1** WebView → подключение устанавливается автоматически,
- если обнаружено **более 1** WebView → необходимо указать `packageName` (работает во всех инструментах `pw_*`, например `pw_getReactTree`, `pw_click`) или вручную использовать `ui_webview` с командой `connect`,
- если WebView не обнаружен → убедитесь, что экран WebView виден и `webContentsDebuggingEnabled=true`.

### Параллельные вызовы `pw_*`

- запросы `pw_*` сериализуются для каждой сессии контроллера, чтобы избежать RPC-гонок при параллельных вызовах (например, `pw_eval` + `pw_getReactTree`).

### Дымовой сценарий (WebView + `pw_*`)

Следующая последовательность позволяет быстро проверить, что CDP-канал и инструменты `pw_*` работают корректно.

1) Список доступных WebView

```json
{
	"command": "list"
}
```

2) (Необязательно) явное подключение при наличии нескольких WebView

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) Простой JS-тест в WebView

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) Тест React-дерева

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Примечание: `pw_getReactTree` теперь имеет быструю предварительную проверку. Когда в текущем WebView нет React-хука (`__REACT_DEVTOOLS_GLOBAL_HOOK__`), инструмент немедленно возвращает пустую структуру и `warning` вместо ожидания полного таймаута RPC.

Ожидаемый результат:
- нет ошибки `Not connected to any WebView`,
- корректный ответ для `pw_eval`,
- возвращённое дерево (или контролируемое сообщение, если экран не является React-приложением).

При неудачном `connect` ответ теперь включает:
- `error` с конкретной причиной (`Reason: ...`),
- `details` (включая `packageName`, `socketName`, диагностическую подсказку).

## Документация инструментов

Подробная документация для каждого инструмента (параметры, примеры) встраивается прямо в бинарник во время компиляции (`include_dir!` / `include_str!` в `src-tauri/src/embedded.rs`). Исходные файлы находятся в `docs/tools/` и доступны на 12 языках:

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

Когда локализованная документация недоступна, инструмент автоматически переключается на английский.

## CI

`.github/workflows/ci.yml` запускается при push/PR в `main`
(с фильтрацией по путям), а также может быть запущен вручную:
- **Задача `test`** — `ubuntu-latest`: `npm ci`, `npm run build`
  (шлюзы качества Wireit), `cargo fmt --check`, `cargo clippy`,
  `cargo deny check`, `cargo machete` и один инструментированный
  прогон `cargo nextest`, обслуживающий и шлюз тестов, и шлюз
  100% покрытия строк; `macos-latest` добавляется в матрицу
  на версионных тегах
- **Задача `test-windows`** — `windows-2025-vs2026`: те же шлюзы,
  пропускается, когда дифф не может затронуть Windows
  (нет изменений в `src-tauri/`, Cargo или workflow)
- **Задача `security-reports`** — `ubuntu-latest`: блокирующий
  шлюз CVE Trivy плюс отчёты JSON + HTML в виде артефактов

Сбой любой тяжёлой задачи отменяет весь прогон, так что остальные
задачи останавливаются немедленно, а не сжигают минуты.
