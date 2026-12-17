# adb_wifi_connect

ADB WiFi를 통해 Android 기기에 연결합니다.

## 설명

네트워크를 통해 기기에 ADB 연결을 설정합니다. 기기의 개발자 옵션에서 **무선 디버깅**(Android 11+) 또는 **ADB over WiFi**가 활성화되어 있어야 합니다.

`ip` 또는 `host`는 서로 교환하여 사용할 수 있습니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| host | string | ✓ | 기기의 호스트네임 또는 IP 주소. `ip`의 별칭. |
| port | number | ✓ | 기기의 ADB 포트 |
| serial | string |  | 선택적 기기 시리얼 |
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
