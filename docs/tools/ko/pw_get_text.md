# pw_get_text

WebView 내 요소의 텍스트 콘텐츠를 가져옵니다.

## 설명

주입된 Playwright 자동화 엔진을 통해 요소를 찾고 전체 텍스트 콘텐츠(`element.textContent`)를 반환하며, 앞뒤 공백을 제거합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 스타일 셀렉터 |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 예제

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
