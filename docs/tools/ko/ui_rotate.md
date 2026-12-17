# ui_rotate

기기 화면을 회전합니다.

## 설명

화면 방향을 세로, 가로 또는 자동 회전 모드로 설정합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| direction | string | ✓ | 목표 회전 방향. 허용 값: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
