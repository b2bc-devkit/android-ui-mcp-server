# pw_wait_for_selector

Playwright 스타일 셀렉터와 일치하는 요소가 WebView에 나타날 때까지 대기합니다.

## 설명

주입된 Playwright 자동화 엔진을 사용하여 지정된 요소가 원하는 상태(`attached` 또는 `visible`)가 될 때까지 폴링합니다. 타임아웃에 도달하면 예외를 발생시킵니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 스타일 셀렉터 |
| timeout | number | | 브라우저 기본값 | Playwright 작업 타임아웃 (밀리초) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초). WebView 또는 페이지 응답이 느린 경우 증가시키세요 |
| state | string | | — | `attached` 또는 `visible`. 생략 시 Playwright 기본값(`visible`) 사용 |
| packageName | string | | — | 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 참고

- `attached` — 요소가 DOM에 존재함 (숨겨져 있을 수 있음)
- `visible` — 요소가 뷰포트에 보임

## 예제

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
