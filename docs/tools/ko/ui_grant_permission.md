# ui_grant_permission

시스템 대화상자 또는 ADB를 통해 앱에 런타임 권한을 부여합니다.

## 설명

앱에 런타임 권한을 부여하려고 시도합니다. 먼저 표시된 권한 대화상자에서 적절한 버튼을 찾아 클릭합니다. 대화상자가 없으면 `adb shell pm grant`로 대체됩니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| packageName | string | ✓ | 앱의 패키지 이름, 예: `com.example.myapp` |
| permission | string | ✓ | 전체 권한 이름, 예: `android.permission.CAMERA` |
| serial | string | | 선택적 기기 시리얼 |

## 예제

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.ACCESS_FINE_LOCATION"
}
```
