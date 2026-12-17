# ui_get_element_bounds

UI 요소의 바운딩 박스와 중심 좌표를 가져옵니다.

## 설명

UI 계층 구조에서 주어진 조건과 일치하는 요소를 검색하고 화면 바운드(`left`, `top`, `right`, `bottom`)와 중심 좌표(`centerX`, `centerY`)를 반환합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| className | string | | Android 클래스 이름, 예: `android.widget.Button` |
| text | string | | 정확한 텍스트 일치 |
| resourceId | string | | 리소스 ID, 예: `com.example:id/submit` |
| contentDesc | string | | 콘텐츠 설명 / 접근성 라벨 |
| packageName | string | | 패키지 이름 필터 |
| xpath | string | | 원시 XPath, 예: `//node[@text="OK"]` |
| serial | string | | 선택적 기기 시리얼 |

최소 하나의 필터 조건이 제공되어야 합니다.

## 예제

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
