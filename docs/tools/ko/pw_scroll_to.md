# pw_scroll_to

element.scrollTo()를 사용하여 요소(또는 페이지)를 절대 위치로 스크롤합니다.

## 설명

스크롤 위치를 정확한 x/y 좌표로 설정합니다. 셀렉터가 제공되지 않으면 문서 스크롤 요소(페이지 수준 스크롤)를 스크롤합니다. WebView에 주입된 Playwright 자동화 엔진을 사용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
| x | number | ✓ | 절대 수평 스크롤 위치 (픽셀 단위) |
| y | number | ✓ | 절대 수직 스크롤 위치 (픽셀 단위) |
<!-- TOOL_PARAMETERS_END -->

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 절대 위치를 설정합니다 (상대적 델타를 사용하는 `pw_scroll`과 다름)
- `x: 0, y: 0`을 사용하여 맨 위로 스크롤합니다

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 100,
  "y": 200
}
```
<!-- TOOL_EXAMPLES_END -->
