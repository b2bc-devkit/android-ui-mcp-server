# ui_screenshot_region

화면의 특정 영역 스크린샷을 캡처합니다.

## 설명

전체 화면의 스크린샷을 찍고 지정된 픽셀 영역으로 크롭합니다. base64 인코딩된 PNG를 반환합니다. UI 요소 셀렉터 없이 특정 영역을 캡처하는 데 유용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| height | number | ✓ | 영역의 높이 (픽셀) |
| serial | string |  | 선택적 기기 시리얼 |
| width | number | ✓ | 영역의 너비 (픽셀) |
| x | number | ✓ | 영역의 왼쪽 가장자리 (픽셀) |
| y | number | ✓ | 영역의 상단 가장자리 (픽셀) |
<!-- TOOL_PARAMETERS_END -->

## 예제

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
