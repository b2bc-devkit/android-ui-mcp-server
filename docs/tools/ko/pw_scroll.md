# pw_scroll

element.scrollBy()를 사용하여 요소 또는 페이지를 상대적 델타만큼 스크롤합니다.

## 설명

JavaScript `scrollBy()`를 사용하여 WebView 내부를 스크롤합니다. 네이티브 ADB 터치 제스처를 사용하는 `ui_swipe`와 달리, CSS `touch-action` 또는 `pointer-events`가 네이티브 스와이프 제스처가 WebView 콘텐츠에 도달하는 것을 차단하는 경우에도 작동합니다. 셀렉터가 제공되지 않으면 문서 스크롤 요소(페이지 수준 스크롤)를 스크롤합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | 선택적 기기 시리얼 |
| x | number |  | `0` | 가로 스크롤 오프셋(기본값 0) |
| y | number |  | `0` | 세로 스크롤 오프셋(기본값 0) |
<!-- TOOL_PARAMETERS_END -->

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- CSS `touch-action` 또는 `pointer-events`가 네이티브 터치 제스처를 차단하는 경우에도 작동합니다
- 양수 값으로 아래/오른쪽으로 스크롤, 음수 값으로 위/왼쪽으로 스크롤합니다
- `selector`가 없으면 전체 페이지를 스크롤합니다

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 0,
  "y": 300
}
```
<!-- TOOL_EXAMPLES_END -->
