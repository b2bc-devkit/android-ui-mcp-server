# adb_get_permissions

패키지가 선언하고 요청한 모든 권한과 부여 상태를 나열합니다.

## 설명

앱의 `AndroidManifest.xml`에 선언된 모든 권한, 각 권한의 부여 또는 거부 여부, 권한 타입(`dangerous`, `normal`, `signature` 또는 `unknown`)을 반환합니다.

logcat 노이즈를 읽지 않고 권한 관련 문제를 디버깅하는 데 유용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| package | string | ✓ | 패키지 이름, 예: `com.example.app` |
| serial | string |  | 기기 시리얼 번호 (선택적, 생략 시 첫 번째 기기 사용) |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
