# pw_eval

연결된 WebView 컨텍스트에서 JavaScript 표현식을 평가합니다.

## 설명

주입된 Playwright 자동화 엔진을 통해 WebView 내부에서 JavaScript를 실행합니다. 단일 표현식 값은 있는 그대로 전달됩니다. 여러 문장의 코드 또는 변수 선언(`var`/`let`/`const`)이나 `return` 문을 포함하는 코드는 표현식이 이미 IIFE로 시작하지 않는 한 자동으로 IIFE(`(function(){...})()`)로 래핑됩니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | 평가할 JavaScript 표현식 |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초). 결과가 느리게 생성되는 스크립트의 경우 증가시키세요 |
| packageName | string | | — | 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 참고

- 반환 값은 JSON으로 직렬화됩니다
- 최상위 레벨에서 `await`가 필요한 더 복잡한 스크립트에는 `pw_inject_script`를 사용하세요
- IIFE 자동 래핑은 대부분의 여러 문장 케이스를 자동으로 처리합니다

## 예제

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
