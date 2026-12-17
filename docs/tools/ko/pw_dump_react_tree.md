# pw_dump_react_tree

선택적 rootSelector/maxDepth/includeProps를 사용한 React 트리 덤프의 별칭입니다. 읽기 쉬운 트리 요약을 반환합니다.

## 설명

React 컴포넌트 트리를 읽기 쉬운 텍스트 요약으로 덤프합니다. `pw_get_react_tree`에 위임하고 선택적 props를 포함하여 결과를 렌더링합니다. 파이버를 수동으로 검사하지 않고도 React 기반 WebView의 컴포넌트 계층 구조를 이해하는 데 유용합니다.

## 매개변수

| 매개변수 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| rootSelector | string | | — | 루트 셀렉터 (현재 정보 제공용이며, 탐색은 감지된 React 루트에서 시작됨) |
| maxDepth | number | | 10 | 탐색할 최대 깊이 |
| includeProps | string[] | | — | 텍스트 출력에 포함할 prop 이름 목록 (선택 사항) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | WebView를 명시적으로 선택하기 위한 패키지 이름 (선택 사항) |

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 큰 트리의 경우 `maxDepth`를 사용하여 탐색 깊이를 제한하세요
- `includeProps`를 사용하여 출력에 특정 prop 값을 표시하세요

## 예제

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 20, "includeProps": ["onClick", "disabled"] }
```
