# ui_wait_for_activity

특정 Android Activity가 포그라운드 Activity가 될 때까지 대기합니다.

## 설명

정기적인 간격으로 포그라운드 Activity를 폴링하여 예상한 Activity 이름과 일치하거나 타임아웃에 도달할 때까지 확인합니다. 탐색 이벤트 이후 새 화면과 상호작용하기 전에 대기하는 데 유용합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| activity | string | ✓ | — | 대기할 Activity 이름, 예: `com.example.app/.MainActivity` 또는 `.MainActivity` |
| timeout | number | | 10000 | 최대 대기 시간 (밀리초) |
| interval | number | | 500 | 폴링 간격 (밀리초) |
| serial | string | | — | 선택적 기기 시리얼 |

## 예제

```json
{
  "activity": "com.example.app/.DashboardActivity",
  "timeout": 15000
}
```
