# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | **[Русский](README.ru.md)** | [中文](README.zh.md)
<!-- LANG_NAV_END -->

MCP-сервер для Android, автоматизирующий устройства Android через ADB и UIAutomator2.

Он предоставляет **82 MCP-инструмента** в трёх категориях:

| Категория | Префикс | Количество | Описание |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | Связь с устройством через ADB (shell, install, screenshot, logcat, port forwarding, WiFi и т.д.) |
| UI | `ui_*` | 32 | UI-автоматизация через UIAutomator2 (click, swipe, getTree, OCR, image matching, clipboard и т.д.) |
| Playwright | `pw_*` | 28 | Автоматизация WebView через Chrome DevTools Protocol (click, eval, React tree, scroll и т.д.) |

## Архитектура

**Бэкенд на 100% Rust.** Каждый инструмент — это структура, реализующая трейт `McpTool` (см. `crates/mcp-server/src/tools/mcp_tool.rs`), в соответствии с соглашением: **одна структура = один файл**, имя файла = имя инструмента (snake_case), например `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # Общий трейт
├── registry.rs           # Центральная регистрация всех инструментов
├── adb/                  # 22 инструмента ADB
├── ui/                   # 32 инструмента UI
└── pw/                   # 28 инструментов Playwright/WebView
```

Бинарный файл сервера (`android-mcp-server`) одновременно запускает stdio-транспорт MCP (для AI-агентов) и HTTP-сервер админ-панели (axum + Socket.io).

### Админ-панель и i18n

Веб-интерфейс (админ-панель) находится в `ui/src/`. Это React 19 фронтенд, обслуживаемый Rust HTTP-сервером.

```
ui/src/
├── App.tsx               # Корневой компонент — связывает хуки и компоненты
├── types.ts              # Общие типы (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Интернационализация (12 языков)
│   ├── index.ts          #   Агрегатор бандлов, t(), detectLocale()
│   ├── types.ts          #   Типы Locale, LocaleOption
│   └── ui/               #   UI-строки (~160 ключей × 12 языков, en = источник истины)
├── hooks/                # React-хуки (каждый state/logic в отдельном файле)
├── components/           # UI-компоненты (один файл = один компонент)
└── utils/                # Чистые вспомогательные функции (без зависимости от React)
```

### Tauri десктоп-приложение

Админ-панель работает в десктоп-приложении **Tauri** (заменяет бывшее приложение Electron). Приложение Tauri запускает HTTP-сервер в фоновой задаче и открывает окно WebView. AI-клиенты напрямую порождают бинарный файл `android-mcp-server` для stdio-транспорта.

## Сборка

```
npm run build         # vite build (UI) + biome:check (lint) + trivy:scan (блокирующие ворота)
npm run build:ui      # только сборка бандла админ-панели UI
npm run build:rust    # cargo build --release -p mcp-server (Rust-бэкенд)
npm run build:tauri   # cargo build --release -p android-ui-mcp-server-app (приложение Tauri)
npm run dev           # запуск сервера в режиме разработки (cargo run -p mcp-server)
npm start             # то же, что dev (cargo run -p mcp-server)
```

## Тесты

```
cargo test -p mcp-server    # unit-тесты Rust
cargo test -p mcp-common    # тесты общего крейта
cargo clippy -p mcp-server  # lint (блокирующие ворота pedantic/nursery)
```

Подробнее см. [AGENTS.md](AGENTS.md).

## Безопасность (сканирование Trivy CVE)

Проект использует [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) для запуска сканера уязвимостей [Trivy](https://aquasecurity.github.io/trivy/) от Aqua Security. `trivy-scan` загружает официальный бинарный файл Trivy для вашей ОС/процессора при первом использовании, проверяет его контрольную сумму SHA-256 и кеширует в каталоге пользовательского кеша. Ручная установка не требуется.

```
npm run trivy:scan  # сканирование HIGH/CRITICAL (табличный вывод); настраивается через trivy.yaml
```

В CI (`.github/workflows/ci.yml`) задача `test` запускает полную сборку Wireit, включая `trivy:scan` в качестве блокирующего ворота, плюс `cargo check` и `cargo clippy`. Отдельная задача `security-reports` генерирует отчёты JSON + HTML в виде артефактов.

## Библиотеки и инструменты

Проект построен на современном инструментарии. Ключевые библиотеки и инструменты:

| Инструмент | Версия | Роль |
|------|---------|------|
| [Rust](https://www.rust-lang.org/) | stable | Бэкенд-сервер (82 MCP-инструмента, HTTP, stdio, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Только фронтенд UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Сборщик админ-панели UI |
| [Biome](https://biomejs.dev/) | 2.x | Lint + форматирование (заменяет ESLint/Prettier, правила `all` + nursery) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Кэширующий оркестратор сборки (связывает шаги `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Сканирование CVE HIGH/CRITICAL (обёртка `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Десктоп-оболочка для админ-панели (заменяет Electron) |

Этапы сборки (`vite`, `biome:check`, `trivy:scan`) связаны через Wireit и выполняются как единый `npm run build` с кэшированием. Rust проверяется через `cargo check` и `cargo clippy`.

## Настройка WiFi при запуске

- По умолчанию интерактивный мастер настройки WiFi **всегда запускается** при старте MCP и открывает Web UI в браузере.
- Его можно явно отключить с помощью `ADB_WIFI_STARTUP_PROMPT=0` (или `false` / `no` / `off`).
- Когда мастер отключён (`ADB_WIFI_STARTUP_PROMPT=0`), сервер может использовать переменные окружения (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) без открытия UI.

Подробнее см. [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md).

## Выбор устройства (`serial`)

Инструменты, выполняющие команды на устройстве, поддерживают необязательное поле `serial`.

### Поведение

- если указан `serial` → команда направлена на указанное устройство,
- если `serial` опущен и есть ровно 1 `device` → сервер выбирает его автоматически,
- если `serial` опущен и есть более 1 `device` → сервер возвращает понятную ошибку со списком серийных номеров и примером.

Пример ошибки:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

Выполняет команду в контексте UID приложения через `run-as`.

### Параметры

- `packageName` (обязательный) — например `com.mparted`
- `command` (обязательный) — shell-команда, выполняемая под `run-as`
- `serial` (необязательный) — целевое устройство

### Пример использования

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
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
- время ожидания слота очереди можно изменить через `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (по умолчанию `20000`).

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

Подробная документация для каждого инструмента (параметры, примеры) находится в директории `docs/tools/`:

- `docs/tools/ar/` — документация на арабском
- `docs/tools/de/` — документация на немецком

## CI

`.github/workflows/ci.yml` запускается при push/PR в `main`, как на `ubuntu-latest`, так и на `windows-latest`:
- `npm ci && npm run build && npm run test:coverage`
- Отдельная задача `security-scan` запускает сканирование Trivy CVE (HIGH/CRITICAL, `--ignore-unfixed`)
