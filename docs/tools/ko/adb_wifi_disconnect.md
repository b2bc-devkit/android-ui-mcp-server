# adb_wifi_disconnect

ADB WiFi 기기에서 연결을 해제합니다.

## 설명

활성 ADB WiFi 연결을 해제합니다. IP가 제공되지 않은 경우, 연결된 모든 WiFi 기기에서 연결을 해제합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| host | string | ✓ | 연결을 해제할 IP 주소. 모든 WiFi 기기에서 연결 해제하려면 생략하세요. |
| port | number | ✓ | ADB 포트 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
