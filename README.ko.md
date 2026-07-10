# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | **[한국어](README.ko.md)** | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

ADB와 UIAutomator2를 통해 Android 기기를 자동화하는 Android MCP 서버입니다.

세 가지 카테고리의 **82개 MCP 도구**를 제공합니다:

| 카테고리 | 접두사 | 개수 | 설명 |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | ADB를 통한 기기 통신 (shell, install, screenshot, logcat, port forwarding, WiFi 등) |
| UI | `ui_*` | 32 | UIAutomator2를 통한 UI 자동화 (click, swipe, getTree, OCR, image matching, clipboard 등) |
| Playwright | `pw_*` | 28 | Chrome DevTools Protocol을 통한 WebView 자동화 (click, eval, React tree, scroll 등) |

## 아키텍처

각 도구는 `McpTool` 인터페이스(`src/tools/McpTool.ts` 참조)를 구현하는 클래스로 작성되며, Java와 유사한 규칙을 따릅니다: **하나의 클래스 = 하나의 파일**, 파일명 = 클래스명(PascalCase), 예: `DevicesTool.ts` → `adb_devices`.

```
src/tools/
├── McpTool.ts            # 공통 인터페이스
├── registry.ts           # 모든 도구의 중앙 등록
├── invocationContext.ts  # 로깅을 위한 AsyncLocalStorage 컨텍스트
├── toolProgress.ts       # 진행률 보고
├── adb/                  # 22개 ADB 도구
├── ui/                   # 32개 UI 도구
└── pw/                   # 28개 Playwright/WebView 도구
```

### 관리 UI 및 i18n

웹 인터페이스(관리 패널)는 `ui/src/`에 있습니다. 모듈형 React 19 아키텍처로
재구축되었으며 — 모든 컴포넌트, 훅, 유틸은 JSDoc이 포함된 별도의 파일입니다.

```
ui/src/
├── App.tsx               # 루트 컴포넌트 — 훅과 컴포넌트 연결 (~600줄)
├── types.ts              # 공유 타입 (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # 국제화 (12개 언어)
│   ├── index.ts          #   번들 집계, t(), detectLocale()
│   ├── types.ts          #   Locale, LocaleOption 타입
│   └── ui/               #   UI 문자열 (~160개 키 × 12개 언어, en = 원본)
├── hooks/                # React 훅 (각 상태/로직이 별도 파일)
│   ├── useSocket.ts      #   Socket.io 연결 + diagnostic-snapshot/log 이벤트
│   ├── useBootstrap.ts   #   초기 /bootstrap fetch (TanStack Query)
│   ├── useWizard.ts      #   마법사 상태 + API 핸들러 (transport, pairing, connect)
│   ├── useSessions.ts    #   세션 관리 (disconnect, reconnect, quick-reconnect)
│   ├── useConsole.ts     #   콘솔 자동 스크롤 + SimpleBar ref
│   ├── useConnectLookup.ts # Connect-lookup 정보 알림 페이드 애니메이션
│   └── useTools.ts       #   도구 펼치기 + MD 문서 fetch
├── components/           # UI 컴포넌트 (하나의 파일 = 하나의 컴포넌트)
│   ├── Header.tsx        #   헤더 (로고, ADB, 언어, 테마, 핀)
│   ├── InfoSection.tsx   #   상태/정보 배너
│   ├── SessionsList.tsx  #   활성 세션 + 빠른 재연결
│   ├── Wizard.tsx        #   4단계 페어링 마법사 (USB/WiFi/QR/Manual/Connect)
│   ├── AgentsList.tsx    #   배지가 있는 AI 에이전트
│   ├── ToolProgress.tsx  #   진행률 바가 있는 호출 기록
│   ├── ToolsList.tsx     #   MD 문서와 기록이 있는 도구 목록
│   └── Diagnostics.tsx   #   진단 패널 (콘솔, 단계, 소켓, 로그)
└── utils/                # 순수 헬퍼 함수 (React 의존성 없음)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

영어 번들(`i18n/ui/en.ts`)이 UI 키의 원본입니다 — 다른 언어는 런타임에
`en`에서 누락된 키를 상속받습니다. 키는 타입 안전합니다
(`UiStrings = typeof en`), 따라서 키의 오타는 컴파일 시간에 `tsc`에 의해
감지됩니다.

### Electron

관리 패널은 시스템의 기본 브라우저 대신 전용 **Electron** 앱(v43)에서
실행됩니다. MCP 서버가 메인 프로세스입니다 — 시작 후 HTTP 포트를 선택하면
Electron 프로세스를 분리된 자식 프로세스(`stdio: 'ignore'`)로 생성하며,
이 프로세스는 임시 파일에서 포트를 읽고 `http://127.0.0.1:{port}/`를
로드합니다. 이를 통해 서버의 stdio는 AI 에이전트(MCP 프로토콜)에 연결된
상태로 유지되고, Electron은 독립적으로 UI 창으로 실행됩니다.

Electron을 사용할 수 없는 경우(예: CI, 헤드리스 환경), 서버는 대안으로
기본 브라우저를 자동으로 엽니다.

```
electron/
└── launcher.cjs        # Electron 메인 프로세스 — 유일한 진입점, 서버 시작 + 대시보드 열기
```

## 빌드

```
npm run build         # vite build (UI) + tsc (서버) + knip + trivy:scan (차단 게이트)
npm run build:ui      # 관리 UI 번들만 빌드
npm run build:full    # build (build와 동일, 하위 호환성을 위해 유지)
npm run knip          # 독립 실행형 데드 코드 스캔 (knip)
npm run dev           # 개발 모드에서 서버 실행 (tsx, Electron 자동 생성)
npm start             # 컴파일된 서버 실행 (node dist/index.js, Electron 자동 생성)
npm run electron      # Electron 독립 실행 (이미 실행 중인 서버에 연결)
```

## 테스트

```
npm test             # 전체 스위트 (vitest run); MCP_TEST_SERIAL이 없으면 e2e 건너뜀
npm run test:watch   # 감시 모드
npm run test:coverage
npm run test:emulator  # AVD 에뮬레이터 부팅 후 전체 테스트 실행 (e2e + 테스트 에이전트)
npm run test:device    # 실제 기기 선택 후 전체 테스트 실행
```

자세한 내용은 [AGENTS.md](AGENTS.md)를 참조하세요.

## 보안 (Trivy CVE 스캔)

이 프로젝트는 [Aqua Security의 Trivy](https://aquasecurity.github.io/trivy/) 취약점 스캐너를 실행하기 위해 [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan)을 사용합니다. `trivy-scan`은 처음 사용 시 OS/CPU에 맞는 공식 Trivy 바이너리를 다운로드하고, SHA-256 체크섬을 검증한 뒤 사용자 캐시 디렉터리에 캐싱합니다. 수동 설치가 필요하지 않습니다.

`npm run trivy:scan` 작업 하나가 `trivy.yaml`로 구성되어 있습니다.

```
npm run trivy:scan  # HIGH/CRITICAL 스캔 (테이블 출력); trivy.yaml로 구성
```

CI(`.github/workflows/ci.yml`)에서 `test` 작업은 `trivy:scan`을 차단 게이트로 포함한 전체 Wireit 빌드를 실행하고, 별도의 `security-reports` 작업이 JSON + HTML 보고서를 아티팩트로 생성합니다.

## 데드 코드 분석 (Knip)

이 프로젝트는 [Knip](https://knip.dev/)을 사용하여 사용되지 않는 파일, 내보내기, 의존성, 타입을 감지합니다.
Knip은 `npm run build`(`tsc` 이후)의 **차단 단계**이므로, 데드 코드가 있으면 로컬과
CI 모두에서 빌드가 실패합니다.

```
npm run knip              # 독립 실행형 스캔 (문제 발견 시 종료 코드 1)
npx knip --no-exit-code   # 종료 코드 없이 보고서 출력
```

설정은 `knip.json`에 있습니다. 진입점: `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(knip은 `package.json`/`tsconfig.json`에서 `src/index.ts`와 `ui/src/main.tsx`를 자동 감지합니다).

## 라이브러리 및 도구

이 프로젝트는 CPU를 고려한 최신 툴체인으로 구축되었습니다. 주요 라이브러리 및 도구:

| 도구 | 버전 | 역할 |
|------|------|------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | 타입 안전 서버 + UI (strict 모드) |
| [Vite](https://vitejs.dev/) | 8.x | 관리 UI 번들러 (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | 테스트 러너 (유닛 + 계약 + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + 포맷 (ESLint/Prettier 대체, `all` 규칙 + nursery) |
| [Knip](https://knip.dev/) | 6.x | 데드 코드 분석 (블로킹 빌드 단계) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | 캐싱 빌드 오케스트레이터 (`npm run build` 단계 연결) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE 스캔 (`@b2bc-devkit/trivy-scan` 래퍼) |
| [Electron](https://www.electronjs.org/) | 43.x | 관리 대시보드용 데스크톱 셸 |

모든 빌드 단계(`tsc`, `vite`, `knip`, `biome:check`, `trivy:scan`)는
Wireit을 통해 연결되며 캐싱 및 병렬 실행으로 단일 `npm run build`로 실행됩니다.

## 시작 시 WiFi 설정

- 기본적으로 대화형 WiFi 시작 마법사는 MCP 시작 시 **항상 실행**되며 브라우저에서 Web UI를 엽니다.
- `ADB_WIFI_STARTUP_PROMPT=0`(또는 `false` / `no` / `off`)로 명시적으로 비활성화할 수 있습니다.
- 마법사가 비활성화된 경우(`ADB_WIFI_STARTUP_PROMPT=0`), 서버는 UI를 열지 않고 환경 변수(`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`)를 사용할 수 있습니다.

자세한 내용은 [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md)를 참조하세요.

## 기기 선택 (`serial`)

기기에서 명령을 실행하는 도구는 선택적 `serial` 필드를 지원합니다.

### 동작

- `serial`을 제공하면 → 명령이 지정된 기기를 대상으로 합니다,
- `serial`을 생략하고 정확히 1개의 `device`가 있으면 → 서버가 자동으로 선택합니다,
- `serial`을 생략하고 1개 이상의 `device`가 있으면 → 서버가 serial 목록과 예제가 포함된 명확한 오류를 반환합니다.

오류 예시:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

`run-as`를 통해 애플리케이션의 UID 컨텍스트에서 명령을 실행합니다.

### 매개변수

- `packageName` (필수) — 예: `com.mparted`
- `command` (필수) — `run-as` 하에서 실행되는 shell 명령
- `serial` (선택) — 대상 기기

### 사용 예시

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
}
```

### `run-as` 요구사항

- 앱이 설치되어 있어야 합니다,
- 앱이 `run-as`를 지원해야 합니다 (debuggable),
- 명령은 `sh -c`를 통해 실행됩니다 (리다이렉션, `;`, `|` 등 지원).

## WebView 및 Playwright/React 도구 (`pw_*`)

WebView용 Playwright/React 도구는 활성 CDP 연결에서 작동합니다.

### 연결 처리

- 활성 연결이 없고 정확히 **1개**의 WebView가 감지되면 → 연결이 자동으로 설정됩니다,
- **1개 이상**의 WebView가 감지되면 → `packageName`을 지정해야 합니다 (모든 `pw_*` 도구에서 작동, 예: `pw_getReactTree`, `pw_click`) 또는 `connect` 명령과 함께 `ui_webview`를 수동으로 사용해야 합니다,
- WebView가 감지되지 않으면 → WebView 화면이 보이는지, `webContentsDebuggingEnabled=true`인지 확인하세요.

### 병렬 `pw_*` 호출

- `pw_*` 요청은 병렬 호출(예: `pw_eval` + `pw_getReactTree`) 시 RPC 경쟁을 피하기 위해 컨트롤러 세션별로 직렬화됩니다.
- 큐 슬롯 대기 시간은 `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS`(기본값 `20000`)로 변경할 수 있습니다.

### 스모크 시나리오 (WebView + `pw_*`)

다음 순서를 통해 CDP 채널과 `pw_*` 도구가 올바르게 작동하는지 빠르게 확인할 수 있습니다.

1) 사용 가능한 WebView 나열

```json
{
	"command": "list"
}
```

2) (선택) 여러 WebView가 있을 때 명시적 연결

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) WebView에서 간단한 JS 테스트

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) React 트리 테스트

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

참고: `pw_getReactTree`에 빠른 사전 점검이 추가되었습니다. 현재 WebView에 React 훅(`__REACT_DEVTOOLS_GLOBAL_HOOK__`)이 없으면, 도구는 전체 RPC 타임아웃을 기다리지 않고 즉시 빈 구조와 `warning`을 반환합니다.

예상 결과:
- `Not connected to any WebView` 오류가 없음,
- `pw_eval`에 대한 올바른 응답,
- 반환된 트리 (또는 화면이 React 앱이 아닌 경우 제어된 메시지).

`connect` 실패 시, 응답에는 다음이 포함됩니다:
- 특정 이유가 포함된 `error` (`Reason: ...`),
- `details` (`packageName`, `socketName`, 진단 힌트 포함).

## 도구 문서

각 도구의 상세 문서(매개변수, 예시)는 `docs/tools/` 디렉토리에 있습니다:

- `docs/tools/ar/` — 아랍어 문서
- `docs/tools/de/` — 독일어 문서

## CI

`.github/workflows/ci.yml`은 `main`에 대한 push/PR 시 `ubuntu-latest`와 `windows-latest` 모두에서 실행됩니다:
- `npm ci && npm run build && npm run test:coverage`
- 별도의 `security-scan` 작업이 Trivy CVE 스캔(HIGH/CRITICAL, `--ignore-unfixed`)을 실행합니다
