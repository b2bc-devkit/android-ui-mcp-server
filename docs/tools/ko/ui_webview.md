# ui_webview

Chrome DevTools Protocol (CDP)을 사용하여 WebView 콘텐츠와 상호작용합니다.

## 설명

Android WebView 내부의 웹 콘텐츠를 자동화하기 위한 다중 명령 인터페이스를 제공합니다. 패키지 이름으로 특정 WebView에 연결, JavaScript 실행, DOM 요소 쿼리, 탐색, 스크린샷 캡처 및 콘솔 로그 읽기를 지원합니다.

이 도구는 하이브리드 앱, 인앱 브라우저, React Native, Cordova 및 기타 웹 기반 UI 프레임워크를 포함하여 표준 UIAutomator로 접근할 수 없는 웹 콘텐츠의 자동화를 가능하게 합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| command | string | ✓ | 다음 중 하나: `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog` |
| limit | number |  | `getConsoleLog`용 최근 로그 라인 수 |
| packageName | string |  | `connect`용 패키지 이름. 생략 시 첫 번째 사용 가능한 WebView에 자동으로 연결 |
| script | string |  | `evaluate`용 JavaScript 코드 |
| selector | string |  | `querySelector` / `click`용 CSS 셀렉터 |
| serial | string |  | 선택적 기기 시리얼 |
| text | string |  | `type` / `findByText`용 텍스트 |
| url | string |  | `navigate`용 URL |
<!-- TOOL_PARAMETERS_END -->

## 명령

| 명령 | 설명 |
|---------|-------------|
| `list` | 디버깅 가능한 모든 WebView 나열 |
| `connect` | 특정 WebView에 연결 (패키지 이름으로) |
| `disconnect` | 현재 WebView에서 연결 해제 |
| `querySelector` | CSS 셀렉터로 요소 찾기 |
| `click` | CSS 셀렉터로 요소 클릭 |
| `type` | 포커스된 요소에 텍스트 입력 |
| `evaluate` | JavaScript 실행 및 결과 반환 |
| `getText` | 페이지의 모든 텍스트 콘텐츠 가져오기 |
| `findByText` | 특정 텍스트를 포함하는 요소 찾기 |
| `screenshot` | WebView 콘텐츠 스크린샷 찍기 |
| `getSource` | 페이지의 전체 HTML 소스 가져오기 |
| `navigate` | URL로 탐색 |
| `getConsoleLog` | 캡처된 콘솔 로그 항목 가져오기 |
| `clearConsoleLog` | 콘솔 로그 버퍼 지우기 |

## 예제

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
