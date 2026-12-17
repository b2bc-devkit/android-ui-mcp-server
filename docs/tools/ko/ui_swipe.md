# ui_swipe

Android 기기 화면에서 스와이프 제스처를 수행합니다.

## 설명

한 좌표에서 다른 좌표로의 스와이프를 시뮬레이션합니다. 스크롤, 카드 스와이프, 알림 닫기 및 기타 제스처 기반 상호작용에 사용할 수 있습니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| durationMs | number |  | 스와이프 지속 시간 (밀리초, 기본값: 300) |
| serial | string |  | 선택적 기기 시리얼 |
| x1 | number | ✓ | 시작 X 좌표 (픽셀) |
| x2 | number | ✓ | 끝 X 좌표 (픽셀) |
| y1 | number | ✓ | 시작 Y 좌표 (픽셀) |
| y2 | number | ✓ | 끝 Y 좌표 (픽셀) |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x1": 540,
  "y1": 1400,
  "x2": 540,
  "y2": 400
}
```
<!-- TOOL_EXAMPLES_END -->
