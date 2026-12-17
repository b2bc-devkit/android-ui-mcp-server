# pw_press

WebView에서 선택된 요소의 컨텍스트에서 키보드 키를 누릅니다.

## 설명

주입된 Playwright 자동화 엔진을 통해 요소를 찾고 지정된 키보드 키를 누릅니다. 폼 제출(Enter), 체크박스 토글(Space) 또는 키보드 단축키 트리거에 유용합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| key | string | ✓ | 누를 키보드 키 (예: `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "key": "Enter"
}
```
<!-- TOOL_EXAMPLES_END -->
