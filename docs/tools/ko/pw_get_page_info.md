# pw_get_page_info

연결된 WebView 페이지의 현재 URL과 제목을 가져옵니다.

## 설명

`pw_eval`과 달리 이 도구는 JavaScript eval을 필요로 하지 않으며 Content-Security-Policy(CSP)가 `unsafe-eval`을 차단하는 경우에도 작동합니다. 특권 DevTools 호출인 CDP `Page.getNavigationHistory` 명령을 사용합니다. 또한 `pw_*` eval 기반 도구가 작동하지 못하게 하는 CSP가 사용 중인지 여부를 나타내는 `cspBlocking`을 보고합니다.

다음에 유용합니다:
- 해시 또는 히스토리 라우팅을 사용하는 SPA(단일 페이지 앱)에서 현재 URL 감지
- JavaScript 실행 없이 페이지 제목 가져오기
- `pw_*` 도구 타임아웃 원인 진단 (CSP 차단)

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- JavaScript를 실행하지 않으므로 엄격한 CSP 하에서도 작동합니다
- `url`, `title`, `cspBlocking`을 보고합니다

## 예제

```json
{}
```
