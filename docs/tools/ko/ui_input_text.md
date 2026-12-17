# ui_input_text

현재 포커스되거나 선택된 입력 필드에 텍스트를 입력합니다.

## 설명

기기에 텍스트 입력을 전송합니다. 셀렉터로 특정 요소를 대상으로 지정하거나, 셀렉터가 없으면 현재 포커스된 필드에 입력할 수 있습니다.

네이티브 Android 입력과 WebView DOM 입력을 모두 지원합니다. WebView 모드에서는 value 속성을 설정하고 input/change 이벤트를 전달합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| text | string | ✓ | 입력할 텍스트 |
| selector | string | | 입력 전 포커스할 XPath 셀렉터(네이티브) 또는 CSS 셀렉터(WebView) |
| webview | boolean | | `true`인 경우 WebView DOM 요소에 입력 |
| serial | string | | 선택적 기기 시리얼 |

## 예제

포커스된 필드에 입력:
```json
{ "text": "hello@example.com" }
```

특정 요소를 대상으로 지정:
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

WebView에 입력:
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
