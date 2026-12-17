# ui_find_elements

현재 뷰 계층 구조에서 주어진 기준과 일치하는 모든 UI 요소를 찾습니다.

## 설명

UIAutomator2 UI 계층 구조(또는 WebView DOM)에서 하나 이상의 기준과 일치하는 요소를 검색합니다. XPath, 클래스 이름, 텍스트, 리소스 ID, 콘텐츠 설명, 패키지 이름 및 클릭 가능 여부 필터를 지원합니다.

`webview: true`인 경우, CSS 셀렉터를 사용하여 연결된 WebView DOM을 쿼리합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| xpath | string | | 원시 XPath 표현식. 요소는 `<node>` 태그: `//node[@class="..."]` |
| className | string | | Android 클래스 이름, 예: `android.widget.Button` |
| text | string | | 정확한 텍스트 매칭 |
| textContains | string | | 부분 텍스트 매칭 (부분 문자열) |
| resourceId | string | | 리소스 ID, 예: `com.example:id/submit` |
| contentDesc | string | | 콘텐츠 설명 / 접근성 라벨 |
| packageName | string | | 패키지 이름 필터, 예: `com.example.app` |
| clickable | boolean | | 클릭 가능한 요소만 반환 |
| maxResults | number | | 반환할 최대 요소 수 (기본값: 50) |
| webview | boolean | | 네이티브 UI 대신 연결된 WebView DOM에서 검색 |
| cssSelector | string | | WebView 모드용 CSS 셀렉터 (`webview: true`일 때 사용) |
| serial | string | | 선택적 기기 시리얼 (네이티브 UI 모드 전용) |

## 예제

모든 버튼 찾기:
```json
{ "className": "android.widget.Button" }
```

텍스트로 찾기:
```json
{ "text": "Login" }
```

WebView에서 CSS로 찾기:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
