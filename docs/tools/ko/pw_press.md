# pw_press

WebView에서 선택된 요소의 컨텍스트에서 키보드 키를 누릅니다.

## 설명

주입된 Playwright 자동화 엔진을 통해 요소를 찾고 지정된 키보드 키를 누릅니다. 폼 제출(Enter), 체크박스 토글(Space) 또는 키보드 단축키 트리거에 유용합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | 대상 요소의 Playwright 스타일 셀렉터 |
| key | string | ✓ | — | 누를 키보드 키 (예: `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| timeout | number | | 브라우저 기본값 | Playwright 작업 타임아웃 (밀리초) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 예제

```json
{ "selector": "input[type='text']", "key": "Enter" }
```

```json
{ "selector": "#search", "key": "Escape" }
```
