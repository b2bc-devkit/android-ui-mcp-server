# pw_find_interactive

선택적 React 핸들러 메타데이터를 포함하여 인터랙티브 요소를 찾습니다.

## 설명

WebView 내의 모든 인터랙티브 요소(버튼, 입력, 링크, 컨텍스트 메뉴 타겟)를 쿼리하고, CSS 경로, 바운딩 렉트, React 핸들러 유형을 추출한 후 요청된 카테고리로 필터링합니다. DOM을 수동으로 검사하지 않고 WebView에서 클릭하거나 포커스할 수 있는 요소를 발견하는 데 유용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 사용 가능한 경우 React 핸들러 메타데이터(예: `onClick`, `onMouseDown`)를 보고합니다
- `filter`를 사용하여 결과를 특정 요소 유형으로 좁히세요

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
