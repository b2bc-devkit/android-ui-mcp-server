# ui_find_elements

현재 뷰 계층 구조에서 주어진 기준과 일치하는 모든 UI 요소를 찾습니다.

## 설명

UIAutomator2 UI 계층 구조(또는 WebView DOM)에서 하나 이상의 기준과 일치하는 요소를 검색합니다. XPath, 클래스 이름, 텍스트, 리소스 ID, 콘텐츠 설명, 패키지 이름 및 클릭 가능 여부 필터를 지원합니다.

`webview: true`인 경우, CSS 셀렉터를 사용하여 연결된 WebView DOM을 쿼리합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 (네이티브 UI 모드 전용) |
| xpath | string | ✓ | 원시 XPath 표현식. 요소는 `<node>` 태그: `//node[@class="..."]` |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
