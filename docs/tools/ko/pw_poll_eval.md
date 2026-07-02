# pw_poll_eval

중지 조건이 충족되거나 maxIterations에 도달할 때까지 pw_eval을 반복적으로 실행합니다.

## 설명

중지 조건이 충족되거나 `maxIterations`에 도달할 때까지 WebView에서 JavaScript 표현식을 반복적으로 평가합니다. 중지 조건은 현재 반복의 로컬 변수 `result`로 평가되는 JavaScript 불리언 표현식입니다. 단일 eval로 관찰할 수 없는 비동기 상태 변화를 대기하는 데 유용합니다.

## 매개변수

| 매개변수 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| expression | string | yes | — | 각 반복에서 실행되는 JavaScript 표현식 |
| stopCondition | string | yes | — | 현재 반복의 로컬 변수 `result`로 평가되는 JavaScript 불리언 표현식 |
| maxIterations | number | yes | — | 최대 폴링 반복 횟수 |
| intervalMs | number | yes | — | 반복 간 지연 시간 (밀리초) |
| returnAll | boolean | | false | true인 경우 모든 반복 결과를 반환하고, 그렇지 않으면 마지막 결과만 반환 |
| timeoutMs | number | | 30000 | evaluate의 반복당 RPC 타임아웃 |
| packageName | string | | — | WebView를 명시적으로 선택하기 위한 패키지 이름 (선택 사항) |

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- `stopCondition` 표현식은 현재 반복의 값에 바인딩된 로컬 `result` 변수에 접근할 수 있습니다
- `returnAll: true`를 사용하여 전체 폴링 기록을 확인하세요

## 예제

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
