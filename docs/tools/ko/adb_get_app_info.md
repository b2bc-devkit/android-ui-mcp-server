# adb_get_app_info

설치된 Android 앱에 대한 상세 정보를 가져옵니다.

## 설명

버전 이름, 버전 코드, 설치 경로, 데이터 디렉토리, 분할 APK 및 선언된 권한을 반환합니다. 내부적으로 `adb shell dumpsys package`와 `adb shell pm path`를 사용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| package | string | ✓ | 앱 패키지 이름, 예: `com.example.myapp` |
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
