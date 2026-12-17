# pw_scroll_into_view

element.scrollIntoView()를 사용하여 요소를 보이는 뷰포트 안으로 스크롤합니다.

## 설명

매치된 요소를 부드러운 동작으로 뷰포트 중앙으로 스크롤합니다. 화면 밖의 요소를 상호작용 전에 보이는 영역으로 가져오는 데 유용합니다. WebView에 주입된 Playwright 자동화 엔진을 사용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 뷰포트로 스크롤할 요소의 CSS/Playwright 셀렉터 |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 부드러운 동작으로 요소를 뷰포트 중앙으로 스크롤합니다
- 화면 밖의 요소를 클릭하거나 검사하기 전에 사용하면 유용합니다

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
