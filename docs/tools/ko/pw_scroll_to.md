# pw_scroll_to

element.scrollTo()를 사용하여 요소(또는 페이지)를 절대 위치로 스크롤합니다.

## 설명

스크롤 위치를 정확한 x/y 좌표로 설정합니다. 셀렉터가 제공되지 않으면 문서 스크롤 요소(페이지 수준 스크롤)를 스크롤합니다. WebView에 주입된 Playwright 자동화 엔진을 사용합니다.

## 매개변수

| 매개변수 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | | — | 스크롤 가능한 요소의 CSS/Playwright 셀렉터 (선택 사항 — 기본값은 페이지) |
| x | number | | 0 | 절대 수평 스크롤 위치 (픽셀 단위) |
| y | number | | 0 | 절대 수직 스크롤 위치 (픽셀 단위) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | WebView를 명시적으로 선택하기 위한 패키지 이름 (선택 사항) |

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 절대 위치를 설정합니다 (상대적 델타를 사용하는 `pw_scroll`과 다름)
- `x: 0, y: 0`을 사용하여 맨 위로 스크롤합니다

## 예제

```json
{ "x": 0, "y": 0 }
```

```json
{ "selector": ".scroll-container", "x": 0, "y": 500 }
```
