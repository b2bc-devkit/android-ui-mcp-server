# pw_scroll

element.scrollBy()를 사용하여 요소 또는 페이지를 상대적 델타만큼 스크롤합니다.

## 설명

JavaScript `scrollBy()`를 사용하여 WebView 내부를 스크롤합니다. 네이티브 ADB 터치 제스처를 사용하는 `ui_swipe`와 달리, CSS `touch-action` 또는 `pointer-events`가 네이티브 스와이프 제스처가 WebView 콘텐츠에 도달하는 것을 차단하는 경우에도 작동합니다. 셀렉터가 제공되지 않으면 문서 스크롤 요소(페이지 수준 스크롤)를 스크롤합니다.

## 매개변수

| 매개변수 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | | — | 스크롤 가능한 요소의 CSS/Playwright 셀렉터 (선택 사항 — 기본값은 페이지) |
| deltaX | number | | 0 | 수평 스크롤 델타 (픽셀 단위, 양수 = 오른쪽) |
| deltaY | number | | 0 | 수직 스크롤 델타 (픽셀 단위, 양수 = 아래) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | WebView를 명시적으로 선택하기 위한 패키지 이름 (선택 사항) |

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- CSS `touch-action` 또는 `pointer-events`가 네이티브 터치 제스처를 차단하는 경우에도 작동합니다
- 양수 값으로 아래/오른쪽으로 스크롤, 음수 값으로 위/왼쪽으로 스크롤합니다
- `selector`가 없으면 전체 페이지를 스크롤합니다

## 예제

```json
{ "deltaY": 300 }
```

```json
{ "selector": ".scroll-container", "deltaY": 500 }
```

```json
{ "deltaY": -200 }
```
