# pw_fill

Playwright 스타일 셀렉터를 사용하여 입력 요소를 값으로 채웁니다.

## 설명

주입된 Playwright 자동화 엔진을 통해 연결된 WebView의 input/textarea 요소를 찾고, 기존 내용을 지운 후 지정된 값을 입력합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | 입력 요소를 대상으로 하는 Playwright 스타일 셀렉터 |
| value | string | ✓ | — | 입력에 채울 값 |
| timeout | number | | 브라우저 기본값 | Playwright 작업 타임아웃 (밀리초) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초). WebView 또는 페이지 응답이 느린 경우 증가시키세요 |
| packageName | string | | — | 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 참고

- 채우기 전에 기존 값을 클리어합니다
- 폼을 제출하려면 채운 후 `pw_press`로 `Enter`를 누르세요

## 예제

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
