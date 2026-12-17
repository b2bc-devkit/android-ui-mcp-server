# pw_dump_react_tree

선택적 rootSelector/maxDepth/includeProps를 사용한 React 트리 덤프의 별칭입니다. 읽기 쉬운 트리 요약을 반환합니다.

## 설명

React 컴포넌트 트리를 읽기 쉬운 텍스트 요약으로 덤프합니다. `pw_get_react_tree`에 위임하고 선택적 props를 포함하여 결과를 렌더링합니다. 파이버를 수동으로 검사하지 않고도 React 기반 WebView의 컴포넌트 계층 구조를 이해하는 데 유용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| selector | string |  | 루트 요소의 CSS 셀렉터(선택 사항 — 기본값은 문서 body) |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 큰 트리의 경우 `maxDepth`를 사용하여 탐색 깊이를 제한하세요
- `includeProps`를 사용하여 출력에 특정 prop 값을 표시하세요

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
