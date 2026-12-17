# adb_set_permission

설치된 앱의 Android 런타임 권한을 부여하거나 취소합니다.

## 설명

내부적으로 `adb shell pm grant/revoke <package> <permission>`을 사용합니다. 권한은 앱의 `AndroidManifest.xml`에 선언되어야 합니다. 이 도구는 `dangerous` 타입 권한(런타임 권한)에만 작동합니다; normal 및 signature 권한은 이 방법으로 변경할 수 없습니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | 앱의 패키지 이름, 예: `com.example.myapp` |
| permission | string | ✓ | — | 전체 권한 이름, 예: `android.permission.CAMERA` |
| action | string | | `grant` | 권한을 허용하려면 `grant`, 거부하려면 `revoke` |
| serial | string | | — | 여러 기기가 연결된 경우 선택적 기기 시리얼 |

## 예제

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
