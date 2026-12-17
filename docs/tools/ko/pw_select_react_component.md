# pw_select_react_component

`react=` 셀렉터를 사용하여 WebView에서 React 컴포넌트를 선택합니다.

## 설명

Playwright `react=` 셀렉터 구문을 사용하여 연결된 WebView에서 React 컴포넌트를 찾고 선택합니다. 컴포넌트 인스턴스, props 및 DOM 노드에 대한 정보를 반환합니다. React 전용 요소와 상호작용하기 전의 첫 단계로 유용합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| query | string | ✓ | — | `react=ComponentName[prop=value]` 형식의 React 셀렉터 쿼리 |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 참고

- 컴포넌트 이름은 대소문자를 구분합니다
- Prop 필터(`[prop=value]`)는 선택 사항입니다
- 컴포넌트 이름을 확인하려면 먼저 `pw_get_react_tree`를 사용하세요

## 예제

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
