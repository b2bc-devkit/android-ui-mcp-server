# ui_screenshot_element

특정 UI 요소의 스크린샷을 찍습니다.

## 설명

주어진 XPath 셀렉터로 식별된 UI 요소가 차지하는 화면 영역만 캡처합니다. 크롭된 요소 영역의 base64 인코딩된 PNG를 반환합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
| xpath | string | ✓ | 요소를 식별하기 위한 XPath 셀렉터 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
