# pw_click

Playwright 스타일 셀렉터를 사용하여 WebView의 요소를 클릭합니다.

## 설명

주입된 Playwright 자동화 엔진을 통해 요소를 찾은 후 클릭합니다. CSS, XPath, 텍스트 및 역할 셀렉터를 포함한 모든 Playwright 셀렉터 타입을 지원합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 스타일 셀렉터 (CSS, XPath, `text=`, `role=` 등) |
| timeout | number | | 브라우저 기본값 | Playwright 작업 타임아웃 (밀리초) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초). WebView 또는 페이지 응답이 느린 경우 증가시키세요 |
| packageName | string | | — | 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 참고

- 활성 WebView 연결이 필요합니다 (`ui_webview connect` 또는 다른 `pw_*` 도구를 먼저 사용하세요)
- `timeout`으로 Playwright가 요소 클릭 가능 상태를 기다리는 시간을 제어하세요
- `timeoutMs`로 주입된 스크립트의 응답 대기 시간을 제어하세요

## 예제

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
