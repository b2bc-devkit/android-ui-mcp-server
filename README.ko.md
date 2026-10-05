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

이 애플리케이션은 **네이티브 Tauri v2 데스크톱 앱**입니다 — MCP 리스너, ADB, 에뮬레이터 캐시, scrcpy, 진단, 도구 레지스트리 등 모든 백엔드 상태를 소유하는 단일 프로세스입니다. AI 클라이언트는 `android-mcp-proxy`라는 작은 바이너리를 시작하여 stdio ↔ 인증된 localhost TCP를 Tauri 호스트에 연결합니다. React 프론트엔드는 Tauri의 네이티브 IPC(`invoke` + `Channel<UiEvent>`)를 통해서만 백엔드와 통신합니다 — HTTP 서버 없음, Socket.IO 없음, 브라우저 WebSocket 없음.

### 관리 UI 및 i18n

웹 인터페이스(관리 패널)는 `ui/src/`에 있습니다. Tauri의 WebView에 의해 로드되고 네이티브 IPC를 통해 Rust 백엔드와 통신하는 React 19 프론트엔드입니다.

```
ui/src/
├── App.tsx               # 루트 컴포넌트 — 훅과 컴포넌트 연결
├── nativeClient.ts       # @tauri-apps/api의 단일 가져오기 지점 (invoke + Channel)
├── types.ts              # 공유 타입 (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # 국제화 (12개 언어)
│   ├── index.ts          #   번들 집계, t(), detectLocale()
│   ├── types.ts          #   Locale, LocaleOption 타입
│   └── ui/               #   UI 문자열 (~300개 키 × 12개 언어, en = 원본)
├── hooks/                # React 훅 (각 상태/로직이 별도 파일)
│   └── useUiEvents.ts      #   Channel<UiEvent> + 갭 감지 → 재동기화
├── components/           # UI 컴포넌트 (하나의 파일 = 하나의 컴포넌트)
│   └── LivePreviewSection.tsx # 네이티브 Channel<Vec<u8>> 라이브 미리보기 (WebSocket 없음)
└── utils/                # 순수 헬퍼 함수 (React 의존성 없음)
```

### Tauri Desktop App

관리 패널은 **Tauri v2** 데스크톱 앱에서 실행됩니다. Tauri 앱이 백엔드 그 자체입니다 — MCP TCP 리스너를 시작하고, 모든 공유 상태(`AppRuntime`)를 소유하며, Tauri의 네이티브 WebView를 통해 React 프론트엔드를 제공합니다. AI 클라이언트는 `android-mcp-proxy`(작은 stdio ↔ TCP 브리지)를 시작하여 인증된 localhost TCP를 통해 Tauri 앱의 MCP 리스너에 연결합니다. 자세한 내용은 [ARCHITECTURE.md](ARCHITECTURE.md)를 참조하세요.

## Tauri Desktop App

관리 패널은 **Tauri v2** 데스크톱 앱에서 실행됩니다. Tauri 앱이 백엔드 그 자체입니다 — MCP TCP 리스너를 시작하고, 모든 공유 상태(`AppRuntime`)를 소유하며, Tauri의 네이티브 WebView를 통해 React 프론트엔드를 제공합니다. AI 클라이언트는 `android-mcp-proxy`(작은 stdio ↔ TCP 브리지)를 시작하여 인증된 localhost TCP를 통해 Tauri 앱의 MCP 리스너에 연결합니다. 자세한 내용은 [ARCHITECTURE.md](ARCHITECTURE.md)를 참조하세요.

## 영구 UiAutomator2 서버

연결된 각 디바이스에 대해 백엔드는 인스트루멘테이션 하에서 영구적인 [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server)(v10.6.6)를 계속 실행합니다. `ui_*` 도구(UI 트리, 탭/스와이프 액션, 스크린샷)는 서버가 실행 중일 때 이를 통해 처리되며, 그렇지 않으면 일반 `adb shell` 명령으로 투명하게 폴백합니다.

- 두 서버 APK는 GitHub Releases에서 `~/.android-mcp-server/`로 한 번만 다운로드되고, 고정된 SHA-256 다이제스트(scrcpy 서버 JAR와 동일)로 검증된 뒤, 없거나 오래된 경우에만 설치됩니다.
- 디바이스별 상태(`stopped / installing / starting / running / error / disabled`), 서버 버전, 로컬 포워드 포트는 관리 UI에 표시됩니다 — **연결된 기기** 헤더 위젯(ADB 및 scrcpy 위젯 옆)과 각 세션의 세부 정보에서.
- 이 기능은 런타임에 전환(위젯 팝오버의 전역 스위치 / 디바이스별 재시작)하거나 시작 시 `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1`로 비활성화할 수 있습니다.

## 라이브 미리보기 (scrcpy)

관리 UI는 scrcpy v3.1 프로토콜로 디바이스 화면을 미러링할 수 있습니다. 서버 JAR는 세션마다 푸시되고 ADB reverse 터널을 통해 H.264(최대 768 px / 30 fps / 4 Mbps)를 스트리밍하며, 프론트엔드에서 WebCodecs(`@yume-chan/scrcpy-decoder-webcodecs`)로 디코딩됩니다. 터치 입력은 scrcpy 컨트롤 소켓을 통해 디바이스로 다시 주입됩니다. 디바이스별 스트리밍 상태는 **연결된 기기** 헤더의 scrcpy 위젯에 표시됩니다.

## 빌드

모든 빌드 및 품질 게이트는 [Wireit](https://github.com/google/wireit)(Google의 증분 빌드 오케스트레이터)을 통해 연결되며 콘텐츠 해시 캐싱을 사용합니다 — `npm run build`를 다시 실행하면 입력이 변경되지 않은 단계는 건너뜁니다.

```
npm run verify             # 전체 검증 (Wireit 캐싱):
                            #   품질 게이트 (build) + 릴리스 빌드 (rust, tauri, installer)
npm run build              # 품질 게이트만:
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # 관리 UI 번들만 빌드 (vite)
npm run build:rust         # cargo build --release -p mcp-server (Rust 백엔드)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (Tauri 앱)
npm run build:installer    # cargo build --release --manifest-path installer/src-tauri (installer)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### Rust 품질, 프로파일링 및 분석 게이트

```
npm run setup:rust-tools   # 크로스 플랫폼 부트스트랩 — 아래 모든 도구 설치
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, dylint/miri용 nightly 툴체인)

# 차단 게이트 (`npm run build`가 Wireit을 통해 실행):
npm run cargo:fmt          # cargo fmt --check (포맷팅)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (advisories, bans, licenses, sources)
npm run cargo:machete      # cargo machete (미사용 의존성)

# Nightly 전용 게이트 (별도의 rust-analysis.yml CI 워크플로):
npm run cargo:dylint       # 회사 커스텀 린트 (nightly-2026-04-16)
npm run cargo:miri         # 메모리 안전성 / UB 감지 (nightly)
npm run cargo:nightly      # 모두: cargo:dylint + cargo:miri (Wireit 캐싱)

# 벤치마크 (온디맨드):
npm run bench              # criterion CPU 벤치마크
npm run bench:callgrind    # gungraun (Callgrind) 명령어 카운트 벤치마크

# 프로파일링 (온디맨드):
npm run profile:flamegraph # CPU 플레임그래프
npm run profile:samply     # CPU 샘플링 프로파일러
npm run profile:dhat       # 힙 프로파일링 (feature dhat-heap)
```

## 테스트

```
cargo test -p mcp-server    # Rust 유닛 테스트
cargo test -p mcp-common    # 공유 크레이트 테스트
npm run test:e2e            # build:rust (Wireit) + Playwright e2e 테스트
cargo run -p mcp-server --example uia2_live
                            # 연결된 디바이스/에뮬레이터에서
                            # UiAutomator2 라이브 E2E 검증 (첫 번째 인자는 serial)
```

자세한 내용은 [AGENTS.md](AGENTS.md)를 참조하세요.

## 보안 (Trivy CVE 스캔)

이 프로젝트는 [Aqua Security의 Trivy](https://aquasecurity.github.io/trivy/) 취약점 스캐너를 실행하기 위해 [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan)을 사용합니다. `trivy-scan`은 처음 사용 시 OS/CPU에 맞는 공식 Trivy 바이너리를 다운로드하고, SHA-256 체크섬을 검증한 뒤 사용자 캐시 디렉터리에 캐싱합니다. 수동 설치가 필요하지 않습니다.

```
npm run trivy:scan  # HIGH/CRITICAL 스캔 (테이블 출력); trivy.yaml로 구성
```

CI(`.github/workflows/ci.yml`)에서 `test` 작업은 `trivy:scan`을 차단 게이트로 포함한 전체 Wireit 빌드와 함께 `cargo fmt --check`, `cargo Clippy`, `cargo deny check`, `cargo machete`, `cargo test`를 실행합니다. 별도의 `security-reports` 작업이 JSON + HTML 보고서를 아티팩트로 생성합니다.

## 라이브러리 및 도구

이 프로젝트는 최신의 CPU 친화적 툴체인으로 구축되었습니다. 주요 라이브러리 및 도구:

| 도구 | 버전 | 역할 |
|------|---------|------|
| [Rust](https://www.rust-lang.org/) | stable | 백엔드 (82개 MCP 도구, Tauri 호스트, 프록시, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | 프론트엔드 UI 전용 (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | 관리 UI 번들러 |
| [Oxlint](https://oxc.rs/) | 1.83 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | 캐싱 빌드 오케스트레이터 (모든 `npm run build` / `verify` 단계 연결) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE 스캔 (`@b2bc-devkit/trivy-scan` 래퍼) |
| [Tauri](https://tauri.app/) | 2.x | 관리 대시보드용 데스크톱 셸 (Electron 대체) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | 의존성 / 라이선스 / 보안 감사 (Wireit 게이트) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | 미사용 의존성 감지 (Wireit 게이트) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | 회사 커스텀 린트 (`tools/dylint/company_lints`, nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | `unsafe` 코드 메모리 안전성 / UB 감지 (nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | CPU 벤치마크 + 회귀 감지 |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | 명령어 카운트 벤치마크 (결정론적, 노이즈 없음) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | CPU 프로파일링 (플레임그래프 시각화) |
| [samply](https://github.com/mstange/samply) | 0.13.x | CPU 샘플링 프로파일러 |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | 힙 프로파일링 + 할당 사이트 분석 |

모든 빌드 단계(`vite`, `lint:check`, `trivy:scan`, `cargo:fmt`, `cargo:clippy`, `cargo:deny`, `cargo:machete`)와 릴리스 빌드(`build:rust`, `build:tauri`, `build:installer`)는 Wireit을 통해 연결되며 콘텐츠 해시 캐싱과 함께 단일 `npm run build` / `npm run verify`로 실행됩니다. Nightly 전용 분석(dylint, miri)은 별도의 `rust-analysis.yml` CI 워크플로에서 실행됩니다.

## 시작 시 WiFi 설정

- 대화형 WiFi 설정 마법사는 관리 대시보드 UI에서 사용할 수 있습니다(Tauri app).
- 페어링 및 연결은 마법사 UI를 통해 수행됩니다 — 환경 변수가 필요하지 않습니다.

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

현지화된 문서를 사용할 수 없는 경우, 도구는 자동으로 영어로 대체됩니다.

## CI

`.github/workflows/ci.yml`은 `main`에 대한 push/PR 시 실행됩니다:
- **`test` 작업** — `ubuntu-latest` + `macos-latest` 매트릭스: `npm ci`, `npm run build`(trivy-scan 포함 Wireit 품질 게이트), `cargo fmt --check`, `cargo clippy`, `cargo deny check`, `cargo machete`, `cargo test --workspace`, `npm run test:unit:run`
- **`test-windows` 작업** — `windows-2025-vs2026`: 위와 동일한 게이트
- **`security-reports` 작업** — `ubuntu-latest`: Trivy JSON + HTML 보고서를 아티팩트로 생성
