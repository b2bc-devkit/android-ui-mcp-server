# ui_wait_for_activity

특정 Android Activity가 포그라운드 Activity가 될 때까지 대기합니다.

## 설명

정기적인 간격으로 포그라운드 Activity를 폴링하여 예상한 Activity 이름과 일치하거나 타임아웃에 도달할 때까지 확인합니다. 탐색 이벤트 이후 새 화면과 상호작용하기 전에 대기하는 데 유용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| activity | string | ✓ | 대기할 Activity 이름, 예: `com.example.app/.MainActivity` 또는 `.MainActivity` |
| serial | string |  | 선택적 기기 시리얼 |
| timeoutMs | number |  | 최대 대기 시간 (밀리초) |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
