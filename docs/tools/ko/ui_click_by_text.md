# ui_click_by_text

보이는 텍스트를 매칭하여 네이티브 UI 요소를 클릭합니다.

## 설명

현재 UI 계층 구조에서 텍스트 또는 콘텐츠 설명이 지정된 문자열과 일치하는 요소를 검색한 후 클릭합니다. 정확한 텍스트 매칭과 부분 텍스트 매칭을 지원합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
| text | string | ✓ | 매칭할 텍스트 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
