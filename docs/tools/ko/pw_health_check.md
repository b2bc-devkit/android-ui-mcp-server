# pw_health_check

WebView 및 페이지 응답성 상태를 확인합니다.

## 설명

WebView 내에서 경량 헬스 프로브를 평가하여 페이지 로드 상태, React 존재 여부, DOM 준비 상태, 제목, URL을 확인합니다. 왕복 응답 시간을 측정합니다. 다른 `pw_*` 도구를 실행하기 전에 WebView가 응답하는지 진단하는 데 유용합니다.

## 매개변수

| 매개변수 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | WebView를 명시적으로 선택하기 위한 패키지 이름 (선택 사항) |
| timeoutMs | number | | 30000 | RPC 타임아웃 (밀리초) |

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- `pageLoaded`, `hasReact`, `domReady`, `title`, `url`, `lastResponseMs`를 보고합니다
- `pw_*` 도구가 타임아웃되는 원인을 진단하는 데 사용합니다

## 예제

```json
{}
```

```json
{ "packageName": "com.example.app" }
```
