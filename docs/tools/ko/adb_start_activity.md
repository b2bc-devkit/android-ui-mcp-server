# adb_start_activity

`adb shell am start`를 통해 Android Activity를 시작합니다.

## 설명

명시적(component) 또는 암시적(action/data) 인텐트를 사용하여 Activity를 시작합니다. 인텐트 extras(문자열, 정수, 불리언), 인텐트 플래그 및 Activity가 완전히 시작될 때까지 대기를 지원합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| packageName | string | (또는 action) | 앱 패키지 이름, 예: `com.example.myapp`. `action`이 설정된 경우가 아니면 필수입니다. |
| activity | string | | Activity 클래스 이름, 예: `.MainActivity` 또는 `com.example.app.MainActivity`. `packageName`과 결합하여 컴포넌트를 형성합니다. |
| action | string | | 인텐트 액션, 예: `android.intent.action.VIEW`. 단독으로 사용하거나 `packageName`/`activity`와 함께 사용합니다. |
| data | string | | 인텐트 데이터 URI, 예: `https://example.com` 또는 `package:com.example.app`. |
| extras | object | | 문자열 extras로 전달할 키-값 쌍. 숫자는 `--ei`로, 불리언은 `--ez`로 전달됩니다. |
| flags | string | | 16진수 인텐트 플래그, 예: `0x10000000` (FLAG_ACTIVITY_NEW_TASK). |
| waitForLaunch | boolean | | `true`인 경우, `-W` 플래그를 포함하여 Activity가 완전히 시작될 때까지 명령이 대기합니다. |
| serial | string | | 여러 기기가 연결된 경우 선택적 기기 시리얼. |

## 예제

특정 Activity 열기:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

URL 열기:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

앱 설정 열기:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

extras 전달:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
