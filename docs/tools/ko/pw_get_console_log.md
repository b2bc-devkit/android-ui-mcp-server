# pw_get_console_log

연결된 WebView에서 캡처된 콘솔 로그 항목을 가져옵니다.

## 설명

마지막 연결 또는 버퍼 클리어 이후 연결된 WebView에서 캡처된 콘솔 로그 항목을 반환합니다. 항목에는 로그 레벨, 메시지, 타임스탬프 및 가능한 경우 소스 위치가 포함됩니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고

- 로그 캡처는 WebView 연결이 설정되면 시작됩니다
- 버퍼를 초기화하려면 `pw_clear_console_log`를 사용하세요
- 버퍼는 연결 해제 시 자동으로 클리어됩니다

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
