# pw_clear_console_log

연결된 WebView의 캡처된 콘솔 로그 버퍼를 클리어합니다.

## 설명

연결된 WebView에서 항목을 누적하는 메모리 내 콘솔 로그 버퍼를 초기화합니다. 클리어 후, `pw_get_console_log`는 이 호출 이후에 기록된 항목만 반환합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

```json
{}
```
