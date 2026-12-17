# pw_inject_script

Chrome DevTools Protocol을 통해 연결된 WebView에 JavaScript를 주입하고 실행합니다.

## 설명

CDP의 `Runtime.evaluate`를 사용하여 WebView 페이지 컨텍스트에서 임의의 JavaScript 코드를 실행합니다. 비동기 작업을 위한 `await`를 지원합니다. `pw_eval`과 달리 스크립트는 IIFE 래핑 없이 직접 실행되어 실행 컨텍스트에 대한 완전한 제어를 제공합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| script | string | ✓ | — | 실행할 JavaScript 코드. `await` 사용 가능 |
| packageName | string | | — | 여러 WebView가 있는 경우 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 참고

- 스크립트는 `window`, `document` 등에 접근할 수 있는 WebView의 페이지 컨텍스트에서 실행됩니다
- 최상위 레벨에서 `await`를 지원합니다 (CDP가 비동기 평가를 처리)
- 반환 값은 직렬화되어 결과로 반환됩니다

## 예제

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
