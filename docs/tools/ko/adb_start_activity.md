# adb_start_activity

`adb shell am start`를 통해 Android Activity를 시작합니다.

## 설명

명시적(component) 또는 암시적(action/data) 인텐트를 사용하여 Activity를 시작합니다. 인텐트 extras(문자열, 정수, 불리언), 인텐트 플래그 및 Activity가 완전히 시작될 때까지 대기를 지원합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| action | string |  | 인텐트 액션, 예: `android.intent.action.VIEW`. 단독으로 사용하거나 `packageName`/`activity`와 함께 사용합니다. |
| component | string | ✓ | 컴포넌트 이름(예: 'com.example/.MainActivity') |
| data | string |  | 인텐트 데이터 URI, 예: `https://example.com` 또는 `package:com.example.app`. |
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼. |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
