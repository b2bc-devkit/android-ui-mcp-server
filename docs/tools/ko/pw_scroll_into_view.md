# pw_scroll_into_view

element.scrollIntoView()를 사용하여 요소를 보이는 뷰포트 안으로 스크롤합니다.

## 설명

매치된 요소를 부드러운 동작으로 뷰포트 중앙으로 스크롤합니다. 화면 밖의 요소를 상호작용 전에 보이는 영역으로 가져오는 데 유용합니다. WebView에 주입된 Playwright 자동화 엔진을 사용합니다.

## 매개변수

| 매개변수 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | yes | — | 뷰포트로 스크롤할 요소의 CSS/Playwright 셀렉터 |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | WebView를 명시적으로 선택하기 위한 패키지 이름 (선택 사항) |

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- 부드러운 동작으로 요소를 뷰포트 중앙으로 스크롤합니다
- 화면 밖의 요소를 클릭하거나 검사하기 전에 사용하면 유용합니다

## 예제

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": ".list-item:nth-child(42)", "timeoutMs": 10000 }
```
