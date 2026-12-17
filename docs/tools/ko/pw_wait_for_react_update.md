# pw_wait_for_react_update

연결된 WebView에서 React Fiber 업데이트가 발생할 때까지 대기합니다.

## 설명

주입된 자동화 엔진을 통해 React Fiber 커밋 이벤트를 수신합니다. React state/props 업데이트 사이클이 완료되면 완료됩니다. 비동기 React state 변경과 자동화를 동기화하는 데 유용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | 텍스트를 관찰할 대상 셀렉터 |
| serial | string |  | — | 선택적 기기 시리얼 |
| timeoutMs | number |  | `5000` | CDP RPC 타임아웃 (밀리초). `timeout`보다 커야 합니다 |
<!-- TOOL_PARAMETERS_END -->

## 참고

- Playwright 타임아웃 전에 CDP 타임아웃이 발생하는 것을 방지하려면 `timeoutMs`가 항상 `timeout`보다 커야 합니다
- 비동기 React state 변경을 유발하는 작업(예: 버튼 클릭, API 호출)을 트리거한 후에 유용합니다

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
