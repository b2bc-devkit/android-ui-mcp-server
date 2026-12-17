# pw_react_set_input

네이티브 세터와 input/change 이벤트 디스패치를 사용하여 React 제어 입력에 값을 설정합니다.

## 설명

네이티브 값 세터를 사용하여 React 제어 입력에 값을 설정하고 `input`/`change` 이벤트를 디스패치하여 React 상태 업데이트를 트리거합니다. 이는 React의 합성 이벤트 시스템을 우회하고 기본 DOM 입력의 값을 직접 업데이트합니다. 표준 DOM 변경을 통한 프로그래밍 방식의 `value` 할당을 무시하는 React 제어 컴포넌트에 필요한 방법입니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 대상 입력 요소의 CSS 셀렉터 |
| serial | string |  | 선택적 기기 시리얼 |
| value | string | ✓ | 입력에 설정할 값 |
<!-- TOOL_PARAMETERS_END -->

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 네이티브 값 세터를 사용하여 React의 제어 입력 가드를 우회합니다
- 기본적으로 `input` 및 `change` 이벤트를 디스패치하여 React 상태 업데이트를 트리거합니다
- `events`를 사용하여 값 설정 후 디스패치할 이벤트를 사용자 정의하세요

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "input[name='email']",
  "value": "user@example.com"
}
```
<!-- TOOL_EXAMPLES_END -->
