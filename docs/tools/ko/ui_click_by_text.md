# ui_click_by_text

보이는 텍스트를 매칭하여 네이티브 UI 요소를 클릭합니다.

## 설명

현재 UI 계층 구조에서 텍스트 또는 콘텐츠 설명이 지정된 문자열과 일치하는 요소를 검색한 후 클릭합니다. 정확한 텍스트 매칭과 부분 텍스트 매칭을 지원합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| text | string | ✓ | — | 매칭할 텍스트 |
| exact | boolean | | true | `true`인 경우 텍스트가 정확히 일치해야 함. `false`인 경우 부분 매칭 사용. |
| includeContentDescription | boolean | | true | `contentDescription` / 접근성 라벨에서도 검색 |
| clickableOnly | boolean | | true | 클릭 가능으로 표시된 요소만 매칭 |
| serial | string | | — | 선택적 기기 시리얼 |

## 예제

정확한 매칭:
```json
{ "text": "Sign In" }
```

부분 매칭:
```json
{ "text": "Sign", "exact": false }
```
