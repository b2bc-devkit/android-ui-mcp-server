# ui_get_ui_tree

현재 화면의 전체 UI 접근성 트리를 덤프합니다.

## 설명

표시되는 모든 UI 요소의 원시 UIAutomator2 XML 계층 구조를 반환합니다. 전체 화면 구조 파악, 요소 속성 검사, XPath 셀렉터 작성에 유용합니다.

복잡한 화면의 경우 출력이 클 수 있습니다. 대상 쿼리에는 `ui_find_elements` 또는 `ui_get_clickable_elements`를 사용하세요.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

```json
{}
```
