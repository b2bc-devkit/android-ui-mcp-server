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

Каждый инструмент реализован как класс, реализующий интерфейс `McpTool` (см. `src/tools/McpTool.ts`), в соответствии с Java-подобным соглашением: **один класс = один файл**, имя файла = имя класса (PascalCase), например `DevicesTool.ts` → `adb_devices`.

```
src/tools/
├── McpTool.ts            # Общий интерфейс
├── registry.ts           # Центральная регистрация всех инструментов
├── invocationContext.ts  # Контекст AsyncLocalStorage для логирования
├── toolProgress.ts       # Отчёт о прогрессе
├── adb/                  # 22 инструмента ADB
├── ui/                   # 32 инструмента UI
└── pw/                   # 28 инструментов Playwright/WebView
```

### Админ-панель и i18n

Веб-интерфейс (админ-панель) находится в `ui/src/`. Он был переписан на
модульной архитектуре React 19 — каждый компонент, хук и утилита являются
отдельным файлом с JSDoc.

```
ui/src/
├── App.tsx               # Корневой компонент — связывает хуки и компоненты (~600 строк)
├── types.ts              # Общие типы (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Интернационализация (12 языков)
│   ├── index.ts          #   Агрегатор бандлов, t(), detectLocale()
│   ├── types.ts          #   Типы Locale, LocaleOption
│   └── ui/               #   UI-строки (~160 ключей × 12 языков, en = источник истины)
├── hooks/                # React-хуки (каждый state/logic в отдельном файле)
│   ├── useSocket.ts      #   Подключение Socket.io + события diagnostic-snapshot/log
│   ├── useBootstrap.ts   #   Начальный запрос /bootstrap (TanStack Query)
│   ├── useWizard.ts      #   Состояние мастера + API-обработчики (transport, pairing, connect)
│   ├── useSessions.ts    #   Управление сессиями (disconnect, reconnect, quick-reconnect)
│   ├── useConsole.ts     #   Автопрокрутка консоли + ref SimpleBar
│   ├── useConnectLookup.ts # Анимация затухания info-алерта connect-lookup
│   └── useTools.ts       #   Раскрытие инструментов + загрузка MD-документации
├── components/           # UI-компоненты (один файл = один компонент)
│   ├── Header.tsx        #   Шапка (логотип, ADB, язык, тема, пин)
│   ├── InfoSection.tsx   #   Баннер статуса/информации
│   ├── SessionsList.tsx  #   Активные сессии + быстрое переподключение
│   ├── Wizard.tsx        #   4-шаговый мастер сопряжения (USB/WiFi/QR/Manual/Connect)
│   ├── AgentsList.tsx    #   AI-агенты с бейджами
│   ├── ToolProgress.tsx  #   История вызовов с индикаторами прогресса
│   ├── ToolsList.tsx     #   Список инструментов с MD-документацией и историей
│   └── Diagnostics.tsx   #   Панель диагностики (консоль, фаза, сокет, логи)
└── utils/                # Чистые вспомогательные функции (без зависимости от React)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

Английский бандл (`i18n/ui/en.ts`) является источником истины для UI-ключей — другие
языки наследуют недостающие ключи от `en` во время выполнения. Ключи типобезопасны
(`UiStrings = typeof en`), поэтому опечатка в ключе обнаруживается `tsc` во время компиляции.

### Electron

Админ-панель работает в отдельном приложении **Electron** (v43) вместо
системного браузера по умолчанию. MCP-сервер является основным процессом — после запуска
и выбора HTTP-порта он порождает процесс Electron как отсоединённый
дочерний процесс (`stdio: 'ignore'`), который считывает порт из временного файла и загружает
`http://127.0.0.1:{port}/`. Это сохраняет stdio сервера подключённым к AI-
агенту (протокол MCP), в то время как Electron работает независимо как окно UI.

Когда Electron недоступен (например, CI, headless-среды), сервер
автоматически открывает браузер по умолчанию как запасной вариант.

```
electron/
└── launcher.cjs        # Основной процесс Electron — единственная точка входа, запускает сервер + открывает dashboard
```

## Сборка

```
npm run build         # vite build (UI) + tsc (сервер) + knip + trivy:scan (блокирующие ворота)
npm run build:ui      # только сборка бандла админ-панели UI
npm run build:full    # сборка (такая же, как build, сохранена для обратной совместимости)
npm run knip          # отдельное сканирование мёртвого кода (knip)
npm run dev           # запуск сервера в режиме разработки (tsx, авто-запуск Electron)
npm start             # запуск скомпилированного сервера (node dist/index.js, авто-запуск Electron)
npm run electron      # запуск Electron отдельно (подключается к уже работающему серверу)
```

## Тесты

```
npm test             # полный набор (vitest run); e2e пропускается без MCP_TEST_SERIAL
npm run test:watch   # режим наблюдения
npm run test:coverage
npm run test:emulator  # запуск эмулятора AVD и выполнение полных тестов (e2e + test agent)
npm run test:device    # выбор реального устройства и выполнение полных тестов
```

Подробнее см. [AGENTS.md](AGENTS.md).

## Безопасность (сканирование Trivy CVE)

Проект использует [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) для запуска сканера уязвимостей [Trivy](https://aquasecurity.github.io/trivy/) от Aqua Security. `trivy-scan` загружает официальный бинарный файл Trivy для вашей ОС/процессора при первом использовании, проверяет его контрольную сумму SHA-256 и кеширует в каталоге пользовательского кеша. Ручная установка не требуется.

Доступна одна задача `npm run trivy:scan`, настраиваемая через `trivy.yaml`.

```
npm run trivy:scan  # сканирование HIGH/CRITICAL (табличный вывод); настраивается через trivy.yaml
```

В CI (`.github/workflows/ci.yml`) задача `test` запускает полную сборку Wireit, включая `trivy:scan` в качестве блокирующего ворота, а отдельная задача `security-reports` генерирует отчёты JSON + HTML в виде артефактов.

## Анализ мёртвого кода (Knip)

Проект использует [Knip](https://knip.dev/) для обнаружения неиспользуемых файлов, экспортов, зависимостей и типов.
Knip является **блокирующим шагом** в `npm run build` (после `tsc`), поэтому любой мёртвый код приведёт к ошибке сборки
как локально, так и в CI.

```
npm run knip              # отдельное сканирование (код выхода 1 при обнаружении проблем)
npx knip --no-exit-code   # отчёт без кода выхода
```

Конфигурация находится в `knip.json`. Точки входа: `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(knip автоматически определяет `src/index.ts` и `ui/src/main.tsx` из `package.json`/`tsconfig.json`).

## Библиотеки и инструменты

Проект построен на современном, оптимизированном для CPU инструментарии. Ключевые библиотеки и инструменты:

| Инструмент | Версия | Роль |
|------------|--------|------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Типобезопасный сервер + UI (строгий режим) |
| [Vite](https://vitejs.dev/) | 8.x | Сборщик админ-панели (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | Тест-раннер (unit + контракт + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + форматирование (заменяет ESLint/Prettier, правила `all` + nursery) |
| [Knip](https://knip.dev/) | 6.x | Анализ мёртвого кода (блокирующий этап сборки) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Кэширующий оркестратор сборки (связывает шаги `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Сканирование CVE HIGH/CRITICAL (обёртка `@b2bc-devkit/trivy-scan`) |
| [Electron](https://www.electronjs.org/) | 43.x | Десктоп-оболочка для админ-панели |

Все этапы сборки (`tsc`, `vite`, `knip`, `biome:check`, `trivy:scan`)
связаны через Wireit и выполняются как единый `npm run build` с кэшированием и параллельным выполнением.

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
