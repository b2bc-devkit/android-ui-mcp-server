# adb_broadcast_intent

`adb shell am broadcast`를 통해 Android 브로드캐스트 인텐트를 전송합니다.

## 설명

앱 또는 전체 시스템에 브로드캐스트 인텐트를 전송합니다. 시스템 이벤트 트리거, 브로드캐스트 리시버 테스트, 인텐트를 통해 노출된 숨겨진 기능 호출에 유용합니다.

문자열, 정수, 불리언 및 실수 extras를 지원합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| action | string | ✓ | 인텐트 액션, 예: `android.intent.action.BOOT_COMPLETED` |
| extra | string |  | 'key=value' 형식의 선택적 문자열 extra(--es로 전달됨) |
| serial | string |  | 여러 기기가 연결된 경우 대상 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
