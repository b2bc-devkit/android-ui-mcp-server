# ui_wait_for_element

UI 요소가 화면에 나타날 때까지 대기합니다.

## 설명

지정된 요소가 보이거나 타임아웃에 도달할 때까지 폴링합니다. 네이티브 UIAutomator 모드와 WebView DOM 모드 모두에서 작동합니다. 탐색, 콘텐츠 로딩 또는 비동기 상태 변경 이후 대기하는 데 유용합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | 네이티브: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:`, 또는 일반 텍스트. `webview: true`인 경우 CSS 셀렉터 |
| timeoutMs | number | | 10000 | 최대 대기 시간 (밀리초) |
| webview | boolean | | false | `true`인 경우 연결된 WebView DOM에서 CSS 셀렉터를 대기 |
| serial | string | | — | 선택적 기기 시리얼 |

## 참고사항

- WebView 모드에서는 먼저 `ui_webview connect`를 호출해야 합니다
- 성공 시 요소 정보(바운드, 속성)를 반환합니다
- 타임아웃에 도달하여 요소를 찾지 못한 경우 오류를 반환합니다

## 예제

```json
{ "selector": "@id:loadingSpinner", "timeoutMs": 15000 }
```

```json
{ "selector": ".dashboard-content", "webview": true, "timeoutMs": 10000 }
```
