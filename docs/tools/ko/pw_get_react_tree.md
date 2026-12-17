# pw_get_react_tree

연결된 WebView에서 React 컴포넌트 트리를 가져옵니다.

## 설명

주입된 Playwright 자동화 엔진을 통해 React Fiber 트리를 순회하고 컴포넌트 계층 구조의 JSON 표현을 반환합니다. 하이브리드 또는 React 기반 Android 앱에서 React 컴포넌트 구조, props 및 state를 검사하는 데 유용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 검사할 요소의 CSS 셀렉터 |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고

- WebView에서 앱이 React를 사용하고 있어야 합니다
- 큰 트리는 직렬화에 더 오래 걸릴 수 있습니다 — 그에 따라 `timeoutMs`를 증가시키세요
- 특정 컴포넌트와 상호작용하려면 `pw_select_react_component`를 사용하세요

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
