# ui_highlight_element

기기 화면에서 UI 요소를 시각적으로 강조 표시합니다.

## 설명

XPath로 식별된 UI 요소에 색상 오버레이 또는 테두리를 그립니다. 스크린샷 디버깅에 유용합니다 — 강조 표시 후 스크린샷을 찍어 어떤 요소가 대상이었는지 시각적으로 확인할 수 있습니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
| xpath | string | ✓ | 강조 표시할 요소를 식별하는 XPath 셀렉터 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
