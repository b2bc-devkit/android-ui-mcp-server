# pw_wait_for_network_idle

WebView에 보류 중인 XHR 또는 fetch 요청이 없을 때까지 대기합니다.

## 설명

연결된 WebView의 활성 네트워크 요청을 모니터링하고 지정된 유휴 시간 동안 보류 중인 XHR 또는 fetch 요청이 없으면 완료됩니다. 페이지 탐색 후 또는 네트워크 활동을 트리거하는 작업 후에 대기하는 데 유용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | 선택적 기기 시리얼 |
| timeoutMs | number |  | `5000` | 최대 대기 시간 (밀리초) |
<!-- TOOL_PARAMETERS_END -->

## 참고

- XHR과 fetch만 모니터링합니다 — WebSocket이나 기타 프로토콜은 추적하지 않습니다
- 탐색이나 API 호출을 트리거하는 버튼 클릭 후에 사용하세요
- 느린 네트워크 조건에서는 `timeout`을 증가시키세요

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
