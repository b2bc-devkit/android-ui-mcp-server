# pw_find_interactive

선택적 React 핸들러 메타데이터를 포함하여 인터랙티브 요소를 찾습니다.

## 설명

WebView 내의 모든 인터랙티브 요소(버튼, 입력, 링크, 컨텍스트 메뉴 타겟)를 쿼리하고, CSS 경로, 바운딩 렉트, React 핸들러 유형을 추출한 후 요청된 카테고리로 필터링합니다. DOM을 수동으로 검사하지 않고 WebView에서 클릭하거나 포커스할 수 있는 요소를 발견하는 데 유용합니다.

## 매개변수

| 매개변수 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| filter | string | | all | 인터랙티브 요소 유형 필터: `buttons`, `inputs`, `links`, `context-menu-targets`, 또는 `all` |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | WebView를 명시적으로 선택하기 위한 패키지 이름 (선택 사항) |

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 사용 가능한 경우 React 핸들러 메타데이터(예: `onClick`, `onMouseDown`)를 보고합니다
- `filter`를 사용하여 결과를 특정 요소 유형으로 좁히세요

## 예제

```json
{ "filter": "buttons" }
```

```json
{ "filter": "all", "packageName": "com.example.app" }
```
