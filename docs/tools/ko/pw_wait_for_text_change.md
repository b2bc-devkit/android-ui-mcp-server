# pw_wait_for_text_change

요소의 텍스트가 contains/notContains 조건에 일치할 때까지 대기합니다.

## 설명

구성 가능한 간격으로 WebView 내의 요소 텍스트 콘텐츠를 폴링하여 조건이 충족될 때까지 대기합니다. 텍스트가 특정 문자열을 포함할 때까지(`containsText`) 또는 텍스트가 특정 문자열을 더 이상 포함하지 않을 때까지(`notContainsText`) 대기할 수 있습니다. 두 조건을 결합할 수도 있습니다. 폴링은 타임아웃이 만료될 때까지 계속됩니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| originalText | string | ✓ | — | 비교할 원래 텍스트 콘텐츠 |
| selector | string | ✓ | — | 텍스트를 관찰할 대상 셀렉터 |
| serial | string |  | — | 선택적 기기 시리얼 |
| timeoutMs | number |  | `5000` | 최대 대기 시간 (밀리초) |
<!-- TOOL_PARAMETERS_END -->

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- `containsText` 또는 `notContainsText` 중 하나 이상을 제공해야 합니다
- 두 조건을 결합할 수 있습니다 — 두 조건이 모두 충족되면 폴링이 중지됩니다
- 타임아웃이 만료되어 일치하지 않으면 `matched: false`(`success: true`와 함께)를 반환합니다

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button",
  "originalText": "Loading"
}
```
<!-- TOOL_EXAMPLES_END -->
