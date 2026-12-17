# pw_get_react_fiber_key

현재 WebView에서 사용되는 React 내부 파이버 키 접두사를 자동으로 검색합니다.

## 설명

React는 `__reactProps$<key>` 및 `__reactFiber$<key>`와 같은 내부 속성을 DOM 요소에 부여합니다. 여기서 `<key>`는 앱을 리빌드/재설치할 때마다 변경되는 임의의 문자열입니다. 이 도구는 `#root`(또는 `document.body`)의 첫 번째 자식 요소를 검사하고 다음을 반환합니다:
- `keys`: 요소에서 발견된 모든 React 내부 속성 키
- `fiberKeyPrefix`: `pw_eval`과 함께 사용할 수 있는 공유 임의 접미사 (예: `abc123def`)

한 번의 호출로 수동 `pw_eval` 검색 패턴을 대체합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright 스타일 셀렉터 |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 파이버 키 접두사는 앱을 리빌드/재설치할 때마다 변경됩니다 — 대상 앱 재설치 후 다시 실행하세요
- 반환된 `fiberKeyPrefix`를 `pw_eval`과 함께 사용하여 React 내부에 접근합니다

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
