# pw_query_selector_all

WebView에서 Playwright 스타일 셀렉터와 일치하는 모든 DOM 요소를 찾습니다.

## 설명

주입된 Playwright 자동화 엔진을 사용하여 셀렉터와 일치하는 모든 요소를 찾습니다. 요소들의 속성, 어트리뷰트 및 바운딩 박스 목록을 반환합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 스타일 셀렉터 (CSS, XPath, `text=`, `role=` 등) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 예제

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
