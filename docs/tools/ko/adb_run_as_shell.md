# adb_run_as_shell

Android `run-as`(애플리케이션 UID 컨텍스트)를 사용하여 기기에서 쉘 명령을 실행합니다.

## 설명

앱 자체가 실행한 것처럼 쉘 명령을 자체 UID 컨텍스트에서 실행합니다. 앱 전용 파일 읽기, 앱 내부 저장소 접근 또는 앱 번들 바이너리 실행에 유용합니다.

> **참고**: `run-as`는 디버그 가능한 앱에서만 작동합니다. 릴리스 빌드나 시스템 앱은 거부할 수 있습니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| packageName | string | ✓ | run-as로 실행할 Android 패키지 이름, 예: `com.example.myapp` |
| command | string | ✓ | run-as 컨텍스트에서 실행할 쉘 명령 |
| serial | string | | 여러 기기가 연결된 경우 선택적 기기 시리얼 |

## 예제

```json
{
  "packageName": "com.example.myapp",
  "command": "ls /data/user/0/com.example.myapp/files"
}
```

```json
{
  "packageName": "com.example.myapp",
  "command": "cat /data/user/0/com.example.myapp/shared_prefs/settings.xml"
}
```
