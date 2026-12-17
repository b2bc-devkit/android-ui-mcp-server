# adb_broadcast_intent

`adb shell am broadcast`를 통해 Android 브로드캐스트 인텐트를 전송합니다.

## 설명

앱 또는 전체 시스템에 브로드캐스트 인텐트를 전송합니다. 시스템 이벤트 트리거, 브로드캐스트 리시버 테스트, 인텐트를 통해 노출된 숨겨진 기능 호출에 유용합니다.

문자열, 정수, 불리언 및 실수 extras를 지원합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | 인텐트 액션, 예: `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | 브로드캐스트를 제한할 대상 패키지 |
| component | string | | — | 명시적 컴포넌트, 예: `com.example.app/.MyReceiver` |
| extras | object | | — | 키-값 extras (문자열, 숫자, 불리언) |
| serial | string | | — | 여러 기기가 연결된 경우 대상 기기 시리얼 |

## 예제

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
