# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | **[한국어](README.ko.md)** | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

ADB와 UIAutomator2를 통해 Android 기기를 자동화하는 Android MCP 서버입니다.

네 가지 카테고리의 **83개 MCP 도구**를 제공합니다:

| 카테고리 | 접두사 | 개수 | 설명 |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | ADB를 통한 기기 통신 (shell, install, screenshot, logcat, port forwarding, WiFi 등) |
| UI | `ui_*` | 32 | UIAutomator2를 통한 UI 자동화 (click, swipe, getTree, OCR, image matching, clipboard 등) |
| Playwright | `pw_*` | 28 | Chrome DevTools Protocol을 통한 WebView 자동화 (click, eval, React tree, scroll 등) |
| Diagnostics | `diag_*` | 1 | MCP 서버 자체 진단(서버 자체의 내부 로그 읽기 — 진단 패널과 동일한 스트림) |

## 아키텍처

**100% Rust 백엔드.** 각 도구는 `McpTool` 트레이트(`crates/mcp-server/src/tools/registry.rs` 참조)를 구현하는 구조체로 작성되며, 다음 규칙을 따릅니다: **하나의 구조체 = 하나의 파일**, 파일명 = 도구명(snake_case), 예: `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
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
│   └── ui/               #   UI 문자열 (~430개 키 × 12개 언어, en = 원본)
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

## 설치

### macOS (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # 선택 사항: 로그인 시 자동 시작
```

이 formula는 트레이 앱 `android-ui-mcp-server`와 MCP 브리지
`android-mcp-proxy`를 `.app` 번들 없이 유니버설 바이너리 그대로 설치합니다.
배포는 의도적으로 cask를 사용하지 않습니다. Homebrew는 cask로 설치된 실행 파일에
macOS 격리 속성을 전파하며, 이 때문에 서명되지 않은 바이너리가 직접 실행될 때
(AI 클라이언트가 실행하는 `android-mcp-proxy` 포함) 멈추는 문제가 있었습니다.
formula로 설치된 바이너리는 격리되지 않습니다. 더 이상 사용되지 않는 cask에서
마이그레이션하는 경우 먼저 `brew uninstall --cask android-ui-mcp-server`를
실행한 다음 위와 같이 formula를 설치하세요.

**로컬 네트워크 권한.** 무선 디버깅은 LAN 접근이 필요하며, macOS는 모든 연결(앱이 생성한 ADB 서버의 연결 포함)을 앱의 식별자로 귀속시킵니다. 바이너리는 실행 파일에 번들 식별자를 내장하고 있으므로, 네트워크에 처음 접근할 때 macOS가 “로컬 네트워크의 기기에 접근하려고 합니다”라는 프롬프트를 표시할 수 있습니다. 한 번만 승인하면 됩니다. 권한은 번들 식별자에 연결되어 패키지 관리자 업그레이드 후에도 유지됩니다. 프롬프트가 무시되거나 거부된 경우 페어링과 연결이 “No route to host”로 조용히 실패합니다 — 시스템 설정 → 개인정보 보호 및 보안 → 로컬 네트워크에서 앱을 다시 활성화하세요.

### Windows (Scoop)

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

이 패키지는 `android-ui-mcp-server.exe`와 `android-mcp-proxy.exe`를 같은 위치에
설치하고 트레이 앱의 시작 메뉴 바로 가기를 만듭니다. WebView2 Runtime이
필요하며, 이 런타임은 Windows 11과 최신 상태로 유지된 대부분의 Windows 10
시스템에 사전 설치되어 있습니다.
MCP 클라이언트가 처음 연결할 때 트레이 앱이 실행 중이 아니면 자동으로 시작됩니다. 시작 메뉴 바로 가기는 대시보드를 수동으로 열 때만 필요합니다.
이 패키지는 [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false)에 인덱싱되어 있습니다.

### Linux (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # 선택 사항: 로그인 시 자동 시작
```

동일한 Homebrew formula가 macOS와 Linux를 모두 지원합니다. 바이너리는 시스템
GTK/WebKit 라이브러리를 링크하므로, 먼저 배포판의 패키지 관리자로 설치하세요 —
Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, Fedora:
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`. Linux에서는
`brew services`가 systemd 사용자 유닛을 등록합니다.

## 업데이트 및 제거

앱은 자신을 설치한 패키지 관리자를 통해 최신 상태를 유지합니다. 상단 표시줄에는
설치된 버전이 작은 칩으로 표시되며, 여기에 마우스를 올리면 업데이트 세부 정보가
표시됩니다. 새 릴리스가 게시되면 앱은 백그라운드에서 이를 다운로드하고 준비해 두며,
칩은 **다시 시작하여 업데이트** 버튼으로 바뀝니다.

- **macOS/Linux:** 업데이트 확인은 Homebrew tap을 갱신하고 앱이 계속 실행되는 동안
  `brew upgrade`를 실행하므로 재시작하면 즉시 새 버전을 사용할 수 있습니다.
- **Windows:** Scoop은 프로세스가 실행 중인 애플리케이션의 업그레이드를
  거부하므로, 업그레이드는 앱이 재시작되는 동안 분리된 헬퍼 프로세스에 의해
  적용됩니다 — 업데이트 후 첫 실행은 조금 더 오래 걸릴 수 있습니다.

같은 팝오버에는 **제거**도 있으며, 실행 전에 확인 절차를 거칩니다. 앱이 종료되면
분리된 헬퍼 프로세스가 앱을 완전히 제거합니다. macOS/Linux에서는 서비스 관리자(launchd/systemd)가 종료되는
앱을 다시 실행할 수 없도록 먼저 Homebrew 서비스를 중지한 다음 formula를 제거합니다.
Windows에서는 앱이 종료될 때까지 기다린 후 남아 있는 `android-mcp-proxy`
프로세스를 종료하고 `scoop uninstall`을 실행합니다. 두 경우 모두
애플리케이션 데이터 디렉터리도 함께 제거됩니다. 다른 애플리케이션(MCP 클라이언트)이
`android-mcp-proxy`를 위해 생성한 설정 항목은 해당 애플리케이션에 속하므로
그대로 유지됩니다.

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
                            #   품질 게이트 (build) + 릴리스 빌드 (rust, tauri)
npm run build              # 품질 게이트만:
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # 관리 UI 번들만 빌드 (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (Rust 백엔드)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (Tauri 앱)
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
npm run cargo:dylint       # 회사 커스텀 린트 (nightly-2026-10-15)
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
npm run test:e2e            # build:rust (Wireit) + Playwright e2e 테스트
cargo run -p mcp-server --example uia2_live
                            # 연결된 디바이스/에뮬레이터에서
                            # UiAutomator2 라이브 E2E 검증 (첫 번째 인자는 serial)
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # 실제 기기에서 Wireless debugging 페어링을 라이브로 검증;
                            # 6자리 코드가 표시된 페어링 대화 상자가 열려 있어야 함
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
| [Rust](https://www.rust-lang.org/) | stable | 백엔드 (83개 MCP 도구, Tauri 호스트, 프록시, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | 프론트엔드 UI 전용 (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | 관리 UI 번들러 |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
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

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

`run-as`를 통해 애플리케이션의 UID 컨텍스트에서 명령을 실행합니다.

### 매개변수

- `packageName` (필수) — 예: `com.example.myapp`
- `command` (필수) — `run-as` 하에서 실행되는 shell 명령
- `serial` (선택) — 대상 기기

### 사용 예시

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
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

`.github/workflows/ci.yml`은 `main`에 대한 push/PR(경로 필터링 적용) 시 실행되며 수동으로도 트리거할 수 있습니다:
- **`test` 작업** — `ubuntu-latest`: `npm ci`, `npm run build`(Wireit 품질 게이트), `cargo fmt --check`, `cargo clippy`, `cargo deny check`, `cargo machete` 및 커버리지 계측이 적용된 `cargo nextest` 실행 1회를 수행합니다. 이 실행은 테스트 게이트와 100% 라인 커버리지 게이트를 모두 겸하며, `macos-latest`는 버전 태그에 대한 실행에서 매트릭스에 합류합니다
- **`test-windows` 작업** — `windows-2025-vs2026`: 동일한 게이트를 사용하며, `src-tauri/`, Cargo 또는 워크플로 변경 사항이 없어 Windows에 영향을 주지 않는 경우에는 건너뜁니다
- **`security-reports` 작업** — `ubuntu-latest`: Trivy CVE 차단 게이트를 실행하고 JSON + HTML 보고서를 아티팩트로 생성합니다

무거운 작업 중 하나라도 실패하면 전체 실행이 취소되므로, 함께 실행되던 다른 작업은 실행 시간을 계속 낭비하는 대신 즉시 중지됩니다.
