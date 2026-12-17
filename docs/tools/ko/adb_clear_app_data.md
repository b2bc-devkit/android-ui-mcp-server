# adb_clear_app_data

`adb shell pm clear`를 사용하여 앱의 사용자 데이터와 캐시를 삭제합니다.

## 설명

**설정 → 앱 → [앱] → 저장공간 삭제**로 이동하는 것과 동일합니다. 앱이 공장 초기 상태로 재설정됩니다: 모든 파일, 데이터베이스, SharedPreferences 및 캐시가 삭제됩니다. 앱이 제거되는 것이 아니라 사용자 데이터 없이 설치된 상태로 유지됩니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| package | string | ✓ | 삭제할 앱의 패키지 이름, 예: `com.example.myapp` |
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고

- 이 작업은 되돌릴 수 없습니다 — 모든 앱 데이터가 영구적으로 삭제됩니다.
- 삭제하기 전에 앱이 중지되지 않습니다; Android가 자동으로 처리합니다.

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
