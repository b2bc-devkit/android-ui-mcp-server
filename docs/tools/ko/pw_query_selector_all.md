# pw_query_selector_all

WebView에서 Playwright 스타일 셀렉터와 일치하는 모든 DOM 요소를 찾습니다.

## 설명

주입된 Playwright 자동화 엔진을 사용하여 셀렉터와 일치하는 모든 요소를 찾습니다. 요소들의 속성, 어트리뷰트 및 바운딩 박스 목록을 반환합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright 스타일 셀렉터 (CSS, XPath, `text=`, `role=` 등) |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
