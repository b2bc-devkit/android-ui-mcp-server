# pw_click

Playwright 스타일 셀렉터를 사용하여 WebView의 요소를 클릭합니다.

## 설명

주입된 Playwright 자동화 엔진을 통해 요소를 찾은 후 클릭합니다. CSS, XPath, 텍스트 및 역할 셀렉터를 포함한 모든 Playwright 셀렉터 타입을 지원합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright 스타일 셀렉터 (CSS, XPath, `text=`, `role=` 등) |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고

- 활성 WebView 연결이 필요합니다 (`ui_webview connect` 또는 다른 `pw_*` 도구를 먼저 사용하세요)
- `timeout`으로 Playwright가 요소 클릭 가능 상태를 기다리는 시간을 제어하세요
- `timeoutMs`로 주입된 스크립트의 응답 대기 시간을 제어하세요

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
