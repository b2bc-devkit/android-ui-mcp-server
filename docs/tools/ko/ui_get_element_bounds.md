# ui_get_element_bounds

UI 요소의 바운딩 박스와 중심 좌표를 가져옵니다.

## 설명

UI 계층 구조에서 주어진 조건과 일치하는 요소를 검색하고 화면 바운드(`left`, `top`, `right`, `bottom`)와 중심 좌표(`centerX`, `centerY`)를 반환합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
| xpath | string | ✓ | 원시 XPath, 예: `//node[@text="OK"]` |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
