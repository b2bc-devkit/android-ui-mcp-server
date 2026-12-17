# ui_clear_text

셀렉터로 입력 필드의 텍스트를 지웁니다 (네이티브 UI 또는 WebView DOM).

## 설명

**네이티브 모드**: 셀렉터로 필드를 찾고, 클릭하고, 모든 텍스트를 선택하고 삭제합니다. 셀렉터가 일치하지 않으면, 현재 포커스된 `EditText`를 폴백으로 자동으로 찾습니다.

**WebView 모드**(`webview: true`): CSS 셀렉터를 사용하여 연결된 WebView DOM에서 텍스트를 지웁니다.

### 셀렉터 형식 (네이티브 모드)

| 형식 | 예제 |
|--------|---------|
| 일반 텍스트 (현재 필드 값) | `Hello World` |
| 리소스 ID | `@id:com.example:id/emailInput` |
| 클래스 이름 | `@class:android.widget.EditText` |
| 콘텐츠 설명 | `@desc:Email address` |
| XPath | `//node[@text='...']` |

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 셀렉터 (위 형식 참조). WebView 모드의 경우 CSS 셀렉터를 사용하세요. |
| webview | boolean | | `true`인 경우, CSS 셀렉터를 사용하여 연결된 WebView DOM에서 텍스트 클리어 |
| serial | string | | 선택적 기기 시리얼 |

## 예제

```json
{ "selector": "@id:com.example:id/emailInput" }
```

```json
{ "selector": "#email-input", "webview": true }
```
