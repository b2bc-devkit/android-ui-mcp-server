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

**100% Rust 백엔드.** 각 도구는 `McpTool` 트레이트(`crates/mcp-server/src/tools/mcp_tool.rs` 참조)를 구현하는 구조체로 작성되며, 다음 규칙을 따릅니다: **하나의 구조체 = 하나의 파일**, 파일명 = 도구명(snake_case), 예: `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # 공통 트레이트
├── registry.rs           # 모든 도구의 중앙 등록
├── adb/                  # 22개 ADB 도구
├── ui/                   # 32개 UI 도구
└── pw/                   # 28개 Playwright/WebView 도구
```

서버 바이너리(`android-mcp-server`)는 MCP stdio 전송(AI 에이전트용)과 HTTP 관리 UI 서버(axum + Socket.io)를 동시에 시작합니다.

### 관리 UI 및 i18n

웹 인터페이스(관리 패널)는 `ui/src/`에 있습니다. Rust HTTP 서버가 서비스하는 React 19 프론트엔드입니다.

```
ui/src/
├── App.tsx               # 루트 컴포넌트 — 훅과 컴포넌트 연결
├── types.ts              # 공유 타입 (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # 국제화 (12개 언어)
│   ├── index.ts          #   번들 집계, t(), detectLocale()
│   ├── types.ts          #   Locale, LocaleOption 타입
│   └── ui/               #   UI 문자열 (~160개 키 × 12개 언어, en = 원본)
├── hooks/                # React 훅 (각 상태/로직이 별도 파일)
├── components/           # UI 컴포넌트 (하나의 파일 = 하나의 컴포넌트)
└── utils/                # 순수 헬퍼 함수 (React 의존성 없음)
```

### Tauri 데스크톱 앱

관리 패널은 **Tauri** 데스크톱 앱에서 실행됩니다 (이전 Electron 앱을 대체). Tauri 앱은 백그라운드 작업에서 HTTP 서버를 시작하고 WebView 창을 엽니다. AI 클라이언트는 stdio 전송을 위해 `android-mcp-server` 바이너리를 직접 생성합니다.

## 빌드

```
npm run build         # vite build (UI) + biome:check (lint) + trivy:scan (차단 게이트)
npm run build:ui      # 관리 UI 번들만 빌드
npm run build:rust    # cargo build --release -p mcp-server (Rust 백엔드)
npm run build:tauri   # cargo build --release -p android-ui-mcp-server-app (Tauri 앱)
npm run dev           # 개발 모드에서 서버 실행 (cargo run -p mcp-server)
npm start             # dev와 동일 (cargo run -p mcp-server)
```

## 테스트

```
cargo test -p mcp-server    # Rust 유닛 테스트
cargo test -p mcp-common    # 공유 크레이트 테스트
cargo clippy -p mcp-server  # lint (pedantic/nursery 게이트)
```

자세한 내용은 [AGENTS.md](AGENTS.md)를 참조하세요.

## 보안 (Trivy CVE 스캔)

이 프로젝트는 [Aqua Security의 Trivy](https://aquasecurity.github.io/trivy/) 취약점 스캐너를 실행하기 위해 [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan)을 사용합니다. `trivy-scan`은 처음 사용 시 OS/CPU에 맞는 공식 Trivy 바이너리를 다운로드하고, SHA-256 체크섬을 검증한 뒤 사용자 캐시 디렉터리에 캐싱합니다. 수동 설치가 필요하지 않습니다.

```
npm run trivy:scan  # HIGH/CRITICAL 스캔 (테이블 출력); trivy.yaml로 구성
```

CI(`.github/workflows/ci.yml`)에서 `test` 작업은 `trivy:scan`을 차단 게이트로 포함한 전체 Wireit 빌드와 함께 `cargo check` 및 `cargo clippy`를 실행하고, 별도의 `security-reports` 작업이 JSON + HTML 보고서를 아티팩트로 생성합니다.

## 라이브러리 및 도구

이 프로젝트는 최신 툴체인으로 구축되었습니다. 주요 라이브러리 및 도구:

| 도구 | 버전 | 역할 |
|------|------|------|
| [Rust](https://www.rust-lang.org/) | stable | 백엔드 서버 (82개 MCP 도구, HTTP, stdio, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | 프론트엔드 UI 전용 (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | 관리 UI 번들러 |
| [Biome](https://biomejs.dev/) | 2.x | Lint + 포맷 (ESLint/Prettier 대체, `all` 규칙 + nursery) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | 캐싱 빌드 오케스트레이터 (`npm run build` 단계 연결) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE 스캔 (`@b2bc-devkit/trivy-scan` 래퍼) |
| [Tauri](https://tauri.app/) | 2.x | 관리 대시보드용 데스크톱 셸 (Electron 대체) |

빌드 단계(`vite`, `biome:check`, `trivy:scan`)는 Wireit을 통해 연결되며 캐싱과 함께 단일 `npm run build`로 실행됩니다. Rust는 `cargo check`와 `cargo clippy`로 검증됩니다.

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
