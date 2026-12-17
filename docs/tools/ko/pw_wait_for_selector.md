# pw_wait_for_selector

Playwright 스타일 셀렉터와 일치하는 요소가 WebView에 나타날 때까지 대기합니다.

## 설명

주입된 Playwright 자동화 엔진을 사용하여 지정된 요소가 원하는 상태(`attached` 또는 `visible`)가 될 때까지 폴링합니다. 타임아웃에 도달하면 예외를 발생시킵니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 스타일 셀렉터 |
| serial | string |  | — | 선택적 기기 시리얼 |
| timeoutMs | number |  | `5000` | CDP RPC 타임아웃 (밀리초). WebView 또는 페이지 응답이 느린 경우 증가시키세요 |
<!-- TOOL_PARAMETERS_END -->

## 참고

- `attached` — 요소가 DOM에 존재함 (숨겨져 있을 수 있음)
- `visible` — 요소가 뷰포트에 보임

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
